// "Make it happen", among the bar's tools: everything somebody should see without waiting for chance, to the bot
// whose page is open, to the servers, to the first run and around a game. What can't happen now says
// why instead of doing nothing. Each of them is undone by Start over, and the ones that last have their own
// way back here.
import { ChevronDownIcon, ZapIcon } from "lucide-react";
import { Fragment, useEffect, useRef, useState } from "react";
import { changing, hold, refuseNext, savedByAnother, useShelf } from "../d10/shelf";
import { cannotMakeBedrock, type MadeBedrock, NEXT_JAVA } from "../shared/world/bedrock";
import { cannotMakeFact, type MadeFact } from "../shared/world/facts";
import { cannotMake, type Made } from "../shared/world/make";
import { cannotMakeToServer, type MadeToServer } from "../shared/world/makeServer";
import { cannotMakeSetup, type MadeSetup, makeSetup } from "../shared/world/makeSetup";
import { cannotMakeChat, type MadeChat } from "../shared/world/room";
import { cannotMakeView, comesUp, type MadeView, PLAYED } from "../shared/world/viewing";
import { useWorld } from "../shared/world/world";
import {
  cannotMakeToAdmin,
  cannotMakeToBot,
  cannotMakeToFleet,
  isNextForBot,
  makeToAdmin,
  makeToBot,
  makeToFleet,
  TO_ADMIN,
  TO_BOT,
  TO_FLEET,
} from "../today/make";
import { useNow } from "../today/now";
import { BarButton } from "./BarButton";
import type { Choices, Draws } from "./choices";

const ALL: readonly { what: Made; label: string }[] = [
  { what: "no-sale", label: "No sale for 5 minutes" },
  { what: "sells-again", label: "It sells again" },
  { what: "off", label: "Move it off its spot" },
  { what: "back", label: "Put it back" },
  { what: "lobby", label: "The server restarts: into the lobby and back" },
  { what: "fault", label: "A fault in its job" },
  { what: "no-answer", label: "The server doesn't answer a payout" },
  { what: "kick", label: "A kick" },
  { what: "stop-over", label: "Stop it over a due payout" },
];

/** What's told of the bot, and the move of an item. */
const TOLD: readonly { what: MadeFact; label: string }[] = [
  { what: "chest", label: "It opens a chest for 15 seconds" },
  { what: "hurt", label: "It takes damage" },
  { what: "dies", label: "It dies and comes back" },
  { what: "more-health", label: "The server raises its health to 40" },
  { what: "less-health", label: "Its health is back to 20" },
  { what: "slot-lost", label: "One slot isn't known any more, for 20 seconds" },
  { what: "all-lost", label: "It changed worlds: nothing is known, for 14 seconds" },
  { what: "too-old", label: "Its machine is too old for live facts" },
  { what: "new-enough", label: "Its machine was updated" },
  { what: "unread", label: "Its balance can't be read: the server's own text" },
  { what: "long-value", label: "The balance's line is very long" },
  { what: "no-stars", label: "The sidebar has no line “Stars” any more" },
  { what: "readable", label: "Every value can be read again" },
  { what: "job-uses", label: "The job uses the inventory now, for 12 seconds" },
  { what: "refuse-next", label: "The server refuses the next move" },
  { what: "lose-next", label: "The next move's answer gets lost" },
];

/** What comes in the chat of HugoSMP. */
const IN_CHAT: readonly { what: MadeChat; label: string }[] = [
  { what: "payout", label: "A payout arrives" },
  { what: "whisper", label: "A player whispers to the bot" },
  { what: "plugin", label: "A player writes to the bot through a plugin" },
  { what: "named", label: "A player names the bot" },
  { what: "forty", label: "Forty adverts in a minute" },
  { what: "forged", label: "A player writes a line that looks like the server's" },
  { what: "prefix", label: "The server changes its prefix" },
];

/** Who signs in at Microsoft next, and what happens to the Bedrock bot whose page is open. */
const TO_BEDROCK: readonly { what: MadeBedrock; label: string }[] = [
  { what: "friend", label: "The next Bedrock sign-in is your friend's account" },
  {
    what: "own",
    label: `The next Bedrock sign-in is the Microsoft account that's ${NEXT_JAVA} too`,
  },
  { what: "no-xbox", label: "The next Bedrock sign-in has no Xbox profile" },
  { what: "kick-short", label: "Its server kicks it, in words afkfleet doesn't know" },
  { what: "kick-long", label: "Its server kicks it, in 300 characters" },
  { what: "kick-app", label: "Its server kicks it, in words that read like afkfleet's own" },
  { what: "logged-in", label: "The server says that its account is online already" },
  {
    what: "owner-joins",
    label: "Its owner tries to join with Bedrock: nothing shows, the bot isn't told",
  },
  { what: "translator", label: "The machine's Bedrock part restarts" },
  { what: "window", label: "Its job meets a window a Bedrock bot can't open" },
  { what: "keeps", label: "Its first sale shows: the menu keeps the items" },
  { what: "keeps-not", label: "Its first sale shows: the menu doesn't keep them" },
];

/** D8-8: for how long only the fleet's owner and its admins link a Bedrock account. */
const EARLY = [
  { what: "early", label: "The early version: only the Owner and Admins link Bedrock accounts" },
  { what: "all", label: "Everybody may link Bedrock accounts" },
] as const;

/** What happens around the bot, to its view and to who plays. The last ones are what this PC can draw and has. */
type OfThisPc = `pc-${Draws}` | "no-java" | "java";
const TO_VIEW: readonly { what: MadeView | OfThisPc; label: string }[] = [
  { what: "mouse-goes", label: "Fieldmouse goes away" },
  { what: "mouse-comes", label: "Fieldmouse comes back" },
  { what: "player", label: "A player comes near" },
  { what: "hidden-player", label: "An invisible player stands beside it" },
  { what: "mob", label: "A mob walks into the farm" },
  { what: "odd-words", label: "A mob is named “This PC can't draw the view”" },
  { what: "odd-long", label: "Somebody's name has 200 characters" },
  { what: "odd-crowd", label: "100 armour stands with names stand around it" },
  { what: "odd-gone", label: "Those with the odd names go" },
  { what: "behind", label: "The view falls behind" },
  { what: "silent", label: "The view falls silent" },
  { what: "lost", label: "The graphics are lost" },
  { what: "lost-for-good", label: "The graphics are lost, and stay so" },
  { what: "untouched", label: "Nobody touched the view for a while" },
  { what: "full", label: "All of the machine's views are in use" },
  { what: "elsewhere", label: "Your live view is opened on another PC" },
  { what: "old", label: "Its machine is too old for the view" },
  { what: "new", label: "Its machine was updated for the view" },
  { what: "changes", label: "BerryBot changes worlds" },
  { what: "no-place", label: "No machine of the fleet has a free place for BerryBot" },
  { what: "a-place", label: "A machine has a free place for BerryBot" },
  { what: "pc-not", label: "This PC can't draw the view" },
  { what: "pc-slowly", label: "This PC draws slowly" },
  { what: "pc-well", label: "This PC draws it well again" },
  { what: "background", label: "The window was minimised for a minute" },
  { what: "in-a-sale", label: "The next game arrives in the middle of a sale" },
  { what: "in-a-payout", label: "The next game arrives in the middle of a payout" },
  { what: "faster", label: "sam is faster (while your game is on its way)" },
  { what: "held", label: "sam plays as this bot" },
  { what: "held-over", label: "sam gives it back" },
  { what: "taken", label: "sam ends your game (while you play)" },
  { what: "passing", label: "HugoSMP kicks BerryBot: it restarts" },
  { what: "login", label: "HugoSMP kicks BerryBot: somebody joined with its account" },
  { what: "ban", label: "HugoSMP kicks BerryBot: it's banned" },
  { what: "payout-due", label: "A payout falls due" },
  { what: "right-view", label: "alex lowers your right to View" },
  { what: "right-gone", label: "alex stops sharing BerryBot with you" },
  { what: "right-back", label: "alex shares it with you again" },
  { what: "closes", label: "You close afkfleet (while you play)" },
  { what: "updates", label: "You update afkfleet (while you play)" },
  { what: "version", label: "Your Minecraft is another version than the bots'" },
  { what: "no-java", label: "There's no Minecraft: Java Edition on this PC" },
  { what: "java", label: "Minecraft: Java Edition is on this PC again" },
];
const OF_THE_PC: Readonly<Record<OfThisPc, Draws | "nothing" | "prism">> = {
  "pc-well": "well",
  "pc-slowly": "slowly",
  "pc-not": "not",
  "no-java": "nothing",
  java: "prism",
};
const isOfThisPc = (what: MadeView | OfThisPc): what is OfThisPc => Object.hasOwn(OF_THE_PC, what);

const TO_SERVERS: readonly { what: MadeToServer; label: string }[] = [
  { what: "rename", label: "HugoSMP renames its sell menu" },
  { what: "rename-command", label: "HugoSMP renames its sell command" },
  { what: "suggest-command", label: "Another admin suggests that command" },
  { what: "unsuggest-command", label: "Another admin takes that suggestion back" },
  { what: "fixed", label: "Another admin puts the HugoSMP preset right" },
  { what: "version", label: "A new release, with a new HugoSMP preset" },
  { what: "version-asks", label: "A new release that also has a corrected or suggested value" },
  { what: "payout-answer", label: "HugoSMP confirms a payout in other words" },
  { what: "payout-chat", label: "After a payout only a player writes something" },
  { what: "suggest-reply", label: "Somebody else suggests a payout's answer to you" },
  { what: "payout-first", label: "A payout runs when the next menu is opened" },
  { what: "owner", label: "The owner of a shared preset changes it" },
  { what: "owner-deletes", label: "The owner of a shared preset deletes it" },
  { what: "private", label: "sam puts a private preset on Miner_2" },
];

/** To the job somebody writes in the Workshop (D10). */
const TO_JOBS = [
  { what: "saved", label: "sam saves the job you're changing" },
  { what: "refused", label: "The server doesn't take your next save" },
  { what: "held", label: "A bot you may not change has that job too" },
] as const;

/** The first run: at the door, at Microsoft's code, and while an admin's word is waited for. */
const AT_FIRST: readonly { what: MadeSetup; label: string }[] = [
  { what: "fill", label: "Fill in this page" },
  { what: "paste-address", label: "Paste only the address" },
  { what: "paste-refused", label: "Paste an invitation that's used or too old" },
  { what: "paste-silent", label: "Paste one whose server doesn't answer" },
  { what: "paste-user", label: "Paste an address that hides another one" },
  { what: "paste-path", label: "Paste an address with more behind it" },
  { what: "paste-two-addresses", label: "Paste one with two addresses" },
  { what: "paste-two-codes", label: "Paste one with two codes" },
  { what: "paste-own-ca", label: "Paste one of a fleet with its own certificate" },
  { what: "paste-home", label: "Type home-fleet.example.com, which has its own certificate" },
  { what: "other-certificate", label: "Choose a certificate file that's another one" },
  { what: "more-certificates", label: "Choose a certificate file with one more in it" },
  { what: "too-late", label: "The ten minutes for your 2FA are over" },
  { what: "unfinished", label: "You closed afkfleet before your 2FA was set up" },
  { what: "closed-on-codes", label: "You closed afkfleet on the recovery codes' page" },
  { what: "first-time", label: "The Owner's first time: their sign-in was just made on the host" },
  { what: "signed-in", label: "You sign in at Microsoft now" },
  { what: "declined", label: "It's declined at Microsoft" },
  { what: "expired", label: "Microsoft's code runs out" },
  { what: "taken", label: "The account is linked in this fleet already" },
  { what: "yours", label: "It's linked already, and it's yours" },
  { what: "no-java", label: "The account has no Minecraft: Java Edition" },
  { what: "another", label: "You sign in with another account than that one" },
  { what: "banned", label: "Xbox has banned the account" },
  { what: "age", label: "Microsoft wants to know the owner's age" },
  { what: "child", label: "It's a child's account" },
  { what: "country", label: "Xbox isn't there in the account's country" },
  { what: "no-answer", label: "Microsoft doesn't answer" },
  { what: "few-tries", label: "You have 3 tries left at Microsoft today" },
  { what: "no-tries", label: "You have no tries left at Microsoft today" },
  { what: "at-limit", label: "You have as many accounts as you may: 10" },
  { what: "raised", label: "An admin raises your limit" },
  { what: "approved", label: "An admin approves your bot" },
  { what: "refused", label: "An admin refuses your bot" },
  { what: "no-room", label: "No machine of the fleet has room for your bot" },
  { what: "room", label: "A machine of the fleet has room again" },
  { what: "reopen", label: "Close afkfleet and open it again" },
  { what: "new-pc", label: "Sit down at a new PC" },
  { what: "half-way", label: "Leave the setup half-way" },
  { what: "last-page", label: "Go to the setup's last page" },
];

/** What comes of waiting for the person's own Minecraft, and what others do. */
const AT_PLAY: readonly { what: MadeSetup; label: string }[] = [
  { what: "works", label: "Your Minecraft arrives" },
  { what: "version", label: "Your Minecraft is the wrong version" },
  { what: "versions", label: "Its number means two versions" },
  { what: "nothing", label: "No Minecraft arrives" },
  { what: "port", label: "The port is taken" },
  { what: "no-instances", label: "Your launcher's instances were moved" },
  { what: "no-jar", label: "Minecraft's own file isn't on this PC yet" },
  { what: "new-version", label: "The bots move to a new Minecraft version" },
  { what: "own-ca", label: "The fleet has a certificate of its own" },
];

export function MakeItHappen({
  choices,
  onChange,
}: {
  /** What this PC can draw, and which Minecraft it has, are the bar's too. */
  choices: Pick<Choices, "draws" | "pc">;
  onChange: (change: Partial<Choices>) => void;
}) {
  const { world, act } = useWorld();
  const { refusesNext, held } = useShelf();
  const now = useNow();
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLSpanElement>(null);
  const bot = world.open;
  const openBot = world.bots.find(({ name }) => name === bot);
  useEffect(() => {
    if (!open) {
      return;
    }
    const press = (event: PointerEvent) => {
      if (event.target instanceof Node && box.current?.contains(event.target) === false) {
        setOpen(false);
      }
    };
    // Caught first: the app's own windows close on Escape too.
    const key = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.stopPropagation();
        setOpen(false);
        box.current?.querySelector("button")?.focus();
      }
    };
    window.addEventListener("pointerdown", press, true);
    window.addEventListener("keydown", key, true);
    return () => {
      window.removeEventListener("pointerdown", press, true);
      window.removeEventListener("keydown", key, true);
    };
  }, [open]);
  return (
    <span ref={box} data-slot="make-it-happen" className="relative">
      <BarButton
        title="Something that would take long to wait for, for the bot whose page is open"
        expanded={open}
        onClick={() => setOpen(!open)}
      >
        <ZapIcon aria-hidden className="size-3" />
        Make it happen
        <ChevronDownIcon aria-hidden className="size-3" />
      </BarButton>
      {open ? (
        <span className="absolute top-full left-0 z-20 mt-1.5 flex max-h-[calc(100vh-8rem)] w-76 flex-col overflow-y-auto rounded-lg border border-frame-muted bg-frame p-1.5 shadow-lg">
          {openBot === undefined ? null : (
            <>
              <span className="px-2 py-1 text-frame-muted">Why {openBot.name} isn't online</span>
              <Entries
                all={TO_BOT}
                why={(what) => cannotMakeToBot(openBot, what)}
                isNext={isNextForBot}
                onMake={(what) => {
                  makeToBot(openBot, what, world.clock, act);
                  setOpen(false);
                }}
              />
            </>
          )}
          <span className="px-2 py-1 text-frame-muted">To the fleet and this app</span>
          <Entries
            all={TO_FLEET}
            why={(what) => cannotMakeToFleet(world, what, now)}
            onMake={(what) => {
              makeToFleet(what, world.me, act);
              setOpen(false);
            }}
          />
          {world.persona !== "admin" ? null : (
            <>
              <span className="px-2 py-1 text-frame-muted">What an admin sees</span>
              <Entries
                all={TO_ADMIN}
                why={(what) => cannotMakeToAdmin(world, what, now)}
                onMake={(what) => {
                  makeToAdmin(what, world.clock, act);
                  setOpen(false);
                }}
              />
            </>
          )}
          {world.bedrock === null ? null : (
            <>
              <span className="px-2 py-1 text-frame-muted">To Bedrock accounts</span>
              <Entries
                all={EARLY}
                why={(what) => ((what === "early") === world.bedrock?.isEarly ? "It is so" : null)}
                onMake={(what) => {
                  act({ type: "bedrock", step: { do: "early", is: what === "early" } });
                  setOpen(false);
                }}
              />
              <Entries
                all={TO_BEDROCK}
                why={(what) => cannotMakeBedrock(world, what)}
                isNext={(what) => what === world.bedrock?.signer && what !== "friend"}
                onMake={(what) => {
                  const name = bot ?? "";
                  if (what === "friend" || what === "own" || what === "no-xbox") {
                    act({ type: "bedrock", step: { do: "signer", is: what } });
                  } else if (what === "kick-short" || what === "kick-long" || what === "kick-app") {
                    const words =
                      what === "kick-short" ? "short" : what === "kick-long" ? "long" : "app";
                    act({ type: "bedrock", step: { do: "kick", bot: name, words } });
                  } else if (what === "logged-in") {
                    act({ type: "bedrock", step: { do: "logged-in", bot: name } });
                  } else if (what === "translator") {
                    act({ type: "bedrock", step: { do: "translator" } });
                  } else if (what === "window") {
                    act({ type: "bedrock", step: { do: "window", bot: name } });
                  } else if (what === "keeps" || what === "keeps-not") {
                    act({
                      type: "bedrock",
                      step: { do: "keeps", bot: name, is: what === "keeps" },
                    });
                  }
                  setOpen(false);
                }}
              />
            </>
          )}
          {world.view === null ? null : (
            <>
              <span className="px-2 py-1 text-frame-muted">
                {comesUp(world, "held")
                  ? `To the live view, and to who plays as ${PLAYED}`
                  : `To ${PLAYED}: in this version a Bedrock bot has no live view, and nobody plays as it`}
              </span>
              <Entries
                all={TO_VIEW.filter(({ what }) => comesUp(world, what))}
                why={(what) =>
                  !isOfThisPc(what)
                    ? cannotMakeView(world, what)
                    : OF_THE_PC[what] === choices.draws || OF_THE_PC[what] === choices.pc
                      ? "It is so"
                      : null
                }
                isNext={(what) =>
                  (what === "version" && world.setup?.end === "version") ||
                  (what === "in-a-sale" && world.view?.nextWaits === "sale") ||
                  (what === "in-a-payout" && world.view?.nextWaits === "payout")
                }
                onMake={(what) => {
                  if (what === "no-java" || what === "java") {
                    onChange({ pc: what === "java" ? "prism" : "nothing" });
                  } else if (isOfThisPc(what)) {
                    onChange({
                      draws: what === "pc-well" ? "well" : what === "pc-not" ? "not" : "slowly",
                    });
                  } else {
                    act({ type: "view", step: { do: "make", what } });
                    // The same person, with another right from now on: the bar says so too.
                    if (what === "right-view") {
                      onChange({ right: "view" });
                    } else if (what === "right-back") {
                      onChange({ right: "manage" });
                    }
                  }
                  setOpen(false);
                }}
              />
            </>
          )}
          {world.chat === null ? null : (
            <>
              <span className="px-2 py-1 text-frame-muted">In the chat of HugoSMP</span>
              <Entries
                all={IN_CHAT}
                why={(what) => cannotMakeChat(world, what)}
                onMake={(what) => {
                  act({ type: "chat", step: { do: "make", what } });
                  setOpen(false);
                }}
              />
            </>
          )}
          {world.setup === null
            ? null
            : (
                [
                  ["In the first run", AT_FIRST],
                  ["To your own Minecraft, and by others", AT_PLAY],
                ] as const
              ).map(([title, all]) => (
                <Fragment key={title}>
                  <span className="px-2 py-1 text-frame-muted">{title}</span>
                  <Entries
                    all={all}
                    why={(what) => cannotMakeSetup(world, what)}
                    isNext={(what) =>
                      (what === world.setup?.end && what !== "works") ||
                      (what === "own-ca" && world.setup?.ownCa === true) ||
                      (what === "no-instances" && world.setup?.noInstances === true) ||
                      (what === "no-jar" && world.setup?.noJar === true)
                    }
                    onMake={(what) => {
                      act({ type: "setup", step: makeSetup(world, what) });
                      setOpen(false);
                    }}
                  />
                </Fragment>
              ))}
          {world.facts !== null && bot !== null ? (
            <>
              <span className="px-2 py-1 text-frame-muted">
                What's told of {bot}, and its items
              </span>
              <Entries
                all={TOLD}
                why={(what) => cannotMakeFact(world, what, bot)}
                isNext={(what) =>
                  (what === "refuse-next" && world.facts?.bots[bot]?.refuses === true) ||
                  (what === "lose-next" && world.facts?.bots[bot]?.loses === true)
                }
                onMake={(what) => {
                  act({ type: "make-fact", what, bot });
                  setOpen(false);
                }}
              />
            </>
          ) : null}
          {world.persona === "admin" ? (
            <>
              <span className="px-2 py-1 text-frame-muted">In the Workshop</span>
              <Entries
                all={TO_JOBS}
                why={(what) =>
                  what === "refused"
                    ? null
                    : changing() === null
                      ? "Change something of a saved job first"
                      : what === "held"
                        ? world.setup?.role === "Owner"
                          ? "You own the fleet, and may change every bot"
                          : held === null
                            ? null
                            : "It is so"
                        : changing()?.clash != null
                          ? "sam did already"
                          : world.setup?.role === "Owner" && changing()?.by !== "sam"
                            ? "Only with a job that sam made"
                            : null
                }
                isNext={(what) => what === "refused" && refusesNext}
                onMake={(what) => {
                  if (what === "refused") {
                    refuseNext(true);
                  } else if (what === "held") {
                    hold(changing()?.now.id ?? null);
                  } else {
                    savedByAnother(changing()?.now.id ?? "", "sam");
                  }
                  setOpen(false);
                }}
              />
            </>
          ) : null}
          <span className="px-2 py-1 text-frame-muted">To the servers and the presets</span>
          <Entries
            all={TO_SERVERS}
            why={(what) => cannotMakeToServer(world, what)}
            onMake={(what) => {
              act({ type: "make-server", what });
              setOpen(false);
            }}
          />
          <span className="px-2 py-1 text-frame-muted">
            {bot !== null ? `To ${bot}` : "More, for a bot whose page is open."}
          </span>
          {bot === null ? null : (
            <Entries
              all={ALL}
              why={(what) => cannotMake(world, what, bot)}
              onMake={(what) => {
                act({ type: "make", what, bot });
                setOpen(false);
              }}
            />
          )}
        </span>
      ) : null}
    </span>
  );
}

/** What can be made to happen, each with why it can't now. */
function Entries<T extends string>({
  all,
  why,
  isNext,
  onMake,
}: {
  all: readonly { what: T; label: string }[];
  /** Null if it can. */
  why: (what: T) => string | null;
  /** It's chosen already, and counts from the next time on. */
  isNext?: (what: T) => boolean;
  onMake: (what: T) => void;
}) {
  return (
    <ul className="flex flex-col">
      {all.map(({ what, label }) => {
        const reason = why(what);
        return (
          <li key={what}>
            <button
              type="button"
              disabled={reason !== null}
              onClick={() => onMake(what)}
              className="flex w-full flex-col rounded-md px-2 py-1 text-left font-semibold enabled:hover:bg-frame-accent disabled:font-normal disabled:text-frame-muted"
            >
              {label}
              {reason === null ? null : <span>{reason}</span>}
              {isNext?.(what) === true ? (
                <span className="font-normal text-frame-muted">Chosen for the next time</span>
              ) : null}
            </button>
          </li>
        );
      })}
    </ul>
  );
}
