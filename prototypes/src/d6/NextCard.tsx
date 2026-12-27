// The start card (D6): one small card on the overview that says only the next thing: add a bot, wait for an
// admin or for a free place in the fleet, and once a bot is online what was left for later in the guide, one at a time, and at the end once that
// the bot is online and how to play as it. Before all of that it says that no recovery codes are saved, where
// that's so. It keeps its height from one to the next, and what it said last stays until the next visit:
// nothing goes away under the pointer.
import { CircleCheckIcon } from "lucide-react";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { CopyOut } from "../d9/CopyOut";
import { isOnline } from "../shared/bot/state";
import { useShell } from "../shared/shell";
import { Button, Panel } from "../shared/ui";
import type { World } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { GamePictures } from "./GamePictures";
import { approversLine } from "./Linking";
import { NewCodes } from "./NewCodes";
import { nextWords } from "./NotYet";
import { type NextThing, nextThing } from "./progress";
import { YourMinecraft } from "./YourMinecraft";

export function NextCard() {
  const { world, act } = useWorld();
  const { openBot, openLink, openSetup } = useShell();
  const [open, setOpen] = useState<"minecraft" | "pictures" | "codes" | null>(null);
  const due = nextThing(world);
  const hadSome = useRef(false);
  hadSome.current ||= due !== null;
  /** Said once, and it stays for this visit while it's true. */
  const [online, setOnline] = useState<string | null>(null);
  const isOnlineNow = due?.is === "online" ? due.bot : null;
  useEffect(() => {
    if (isOnlineNow !== null) {
      setOnline(isOnlineNow);
      act({ type: "setup", step: { do: "told" } });
    }
  }, [isOnlineNow, act]);
  const next: NextThing | null =
    due === null && world.bots.some((one) => one.name === online && isOnline(one))
      ? { is: "online", bot: online ?? "" }
      : due;
  const card = useRef<HTMLFieldSetElement>(null);
  const hadFocus = useRef(false);
  // What comes next has other buttons, and one that goes takes the focus with it: then the card keeps it.
  useEffect(() => {
    if (hadFocus.current && document.activeElement === document.body) {
      card.current?.focus({ preventScroll: true });
    }
  });
  const words = wordsOf(next, world);
  if (next === null && !hadSome.current) {
    return null;
  }
  const buttons = (): ReactNode => {
    switch (next?.is) {
      case undefined:
      case "joins":
        return null;
      case "no-codes":
        return (
          <>
            <Button data-name="make-new-codes" onClick={() => setOpen("codes")}>
              Make new codes
            </Button>
            {next.canWait ? (
              <Button
                data-name="codes-later"
                variant="outline"
                onClick={() => act({ type: "setup", step: { do: "codes-later" } })}
              >
                Later
              </Button>
            ) : null}
          </>
        );
      case "online":
        return (
          <Button data-name="see-online" variant="outline" onClick={() => openBot(next.bot)}>
            Open {next.bot}
          </Button>
        );
      case "first":
        return (
          <Button data-name="add-first-bot" onClick={openLink}>
            Add a bot
          </Button>
        );
      case "refused":
        return (
          <Button data-name="see-refused" onClick={() => openBot(next.bot)}>
            What to do
          </Button>
        );
      case "unfinished": {
        const bot = world.bots.find((one) => one.name === next.bot);
        return (
          <Button data-name="go-on" onClick={() => openSetup?.(next.bot)}>
            {bot === undefined ? "Go on" : nextWords(world, bot)}
          </Button>
        );
      }
      case "waits":
        return next.isLong ? (
          <CopyOut
            name="copy-reminder"
            label="Copy a reminder"
            text={`Could you approve my account ${next.bot} in afkfleet? It's under Admin, People.`}
          />
        ) : (
          <Button data-name="see-waiting" variant="outline" onClick={() => openBot(next.bot)}>
            Open {next.bot}
          </Button>
        );
      case "no-room":
        return (
          <Button data-name="see-no-room" variant="outline" onClick={() => openBot(next.bot)}>
            Open {next.bot}
          </Button>
        );
      case "minecraft":
      case "pictures":
        return (
          <>
            <Button data-name="set-it-up" onClick={() => setOpen(next.is)}>
              Set it up
            </Button>
            <Button
              data-name="no-thanks"
              variant="outline"
              onClick={() =>
                act({
                  type: "setup",
                  step:
                    next.is === "minecraft"
                      ? { do: "no-thanks" }
                      : { do: "pictures", from: "declined" },
                })
              }
            >
              No thanks
            </Button>
          </>
        );
    }
  };
  return (
    <Panel name="next-thing" title={words.title}>
      <fieldset
        ref={card}
        aria-label={words.title}
        tabIndex={-1}
        onFocus={() => {
          hadFocus.current = true;
        }}
        onBlur={() => {
          hadFocus.current = false;
        }}
        className="flex min-h-10 min-w-0 flex-wrap items-center gap-x-4 gap-y-2 outline-none"
      >
        <div className="flex min-w-0 flex-1 basis-56 flex-col gap-1">
          <p role="status">{words.line}</p>
          {words.ready === undefined ? null : (
            <p data-name="ready-already" className="flex items-start gap-1.5">
              <CircleCheckIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-success" />
              {words.ready}
            </p>
          )}
        </div>
        {/* What was copied stands on a line of its own, so the button stays where it was pressed. */}
        <div
          className={
            next?.is === "waits" && next.isLong ? "contents" : "flex flex-wrap items-center gap-2"
          }
        >
          {buttons()}
        </div>
      </fieldset>
      {open === "minecraft" ? <YourMinecraft onClose={() => setOpen(null)} /> : null}
      {open === "pictures" ? <GamePictures onClose={() => setOpen(null)} /> : null}
      {open === "codes" ? <NewCodes onClose={() => setOpen(null)} /> : null}
    </Panel>
  );
}

/** What the guide has set up already, before there's a bot. */
function readyAlready({ setup }: World): string | undefined {
  return setup === null || setup.minecraft === null
    ? undefined
    : setup.minecraft.workedAt === null
      ? "Your Minecraft is set up. It wasn't tested yet."
      : "Your Minecraft is set up: you can play as it right away.";
}

function wordsOf(
  next: NextThing | null,
  world: World,
): { title: string; line: string; ready?: string | undefined } {
  const approvers = approversLine(world);
  switch (next?.is) {
    case undefined:
      return {
        title: "That's all",
        line: "Your own Minecraft and how items look are under your name at the bottom left, in “This PC”, whenever you want them.",
      };
    case "no-codes":
      return {
        title: "You have no recovery codes saved",
        line: "They're the only way in without your phone. The ones you closed can't be shown again, so make new ones.",
      };
    case "first":
      return {
        title: "Add your first bot",
        line: "It plays Minecraft while you're away. You need the Microsoft account it plays on.",
        ready: readyAlready(world),
      };
    case "refused":
      return {
        title: `${next.bot} was refused`,
        line: `${next.by} didn't approve its account, so it can't start.`,
      };
    case "unfinished":
      return {
        title: `Go on with ${next.bot}`,
        line: "Its account is linked. It isn't started yet.",
      };
    case "waits":
      return next.isLong
        ? {
            title: `${next.bot} still waits for an admin`,
            line: `It's been a day. Maybe nobody has seen it: remind ${approvers}.`,
          }
        : {
            title: "Waiting for an admin",
            line: `${next.bot} starts by itself. Ask ${approvers} to approve it.`,
          };
    case "no-room":
      return {
        title: "The fleet is full",
        line: `${next.bot} waits for a free place in the fleet. ${
          // Nobody stands above the Owner, whose machines they are.
          approvers === "" ? "Stop another bot, or add a machine." : `Ask ${approvers}.`
        }`,
      };
    case "joins":
      return { title: `${next.bot} joins its server`, line: "That takes a moment." };
    case "online":
      return {
        title: `${next.bot} is online`,
        line:
          world.setup?.minecraft == null
            ? "It keeps running when you close afkfleet. To play as it yourself, set up your Minecraft: it's under your name at the bottom left, in “This PC”."
            : "It keeps running when you close afkfleet. To play as it yourself, press “Play as this bot”: your Minecraft joins in its place.",
      };
    case "minecraft":
      return {
        title: `${next.bot} is online. Play as it yourself?`,
        line: "Your own Minecraft can join in its place, whenever you like. That's set up once.",
      };
    case "pictures":
      return {
        title: "Show items as they look in Minecraft?",
        line: "In place of the ones afkfleet draws.",
      };
  }
}
