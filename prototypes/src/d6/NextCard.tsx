// Option D (D6): one small card on the overview that says only the next thing: add a bot, wait for an admin,
// and once a bot is online the two offers, one at a time. It keeps its height from one to the next, and after
// the last one it says where both are from now on, until the next visit: nothing goes away under the pointer.
import { type ReactNode, useEffect, useRef, useState } from "react";
import { CopyOut } from "../d9/CopyOut";
import { useShell } from "../shared/shell";
import { Button, Panel } from "../shared/ui";
import { useWorld } from "../shared/world/world";
import { GamePictures } from "./GamePictures";
import { approversLine } from "./Linking";
import { nextWords } from "./NotYet";
import { type NextThing, nextThing } from "./progress";
import { YourMinecraft } from "./YourMinecraft";

export function NextCard() {
  const { world, act } = useWorld();
  const { openBot, openLink, openSetup } = useShell();
  const [open, setOpen] = useState<"minecraft" | "pictures" | null>(null);
  const next = nextThing(world);
  const hadSome = useRef(false);
  hadSome.current ||= next !== null;
  const card = useRef<HTMLFieldSetElement>(null);
  const hadFocus = useRef(false);
  // What comes next has other buttons, and one that goes takes the focus with it: then the card keeps it.
  useEffect(() => {
    if (hadFocus.current && document.activeElement === document.body) {
      card.current?.focus({ preventScroll: true });
    }
  });
  const words = wordsOf(next, world.bots.length > 0 ? approversLine(world) : "");
  if (next === null && !hadSome.current) {
    return null;
  }
  const buttons = (): ReactNode => {
    switch (next?.is) {
      case undefined:
      case "joins":
        return null;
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
        <p role="status" className="min-w-0 flex-1 basis-56">
          {words.line}
        </p>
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
    </Panel>
  );
}

function wordsOf(next: NextThing | null, approvers: string): { title: string; line: string } {
  switch (next?.is) {
    case undefined:
      return {
        title: "That's all",
        line: "Your own Minecraft and how items look are under Profile, “This PC”, whenever you want them.",
      };
    case "first":
      return {
        title: "Add your first bot",
        line: "It plays Minecraft while you're away. You need the Microsoft account it plays on.",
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
    case "joins":
      return { title: `${next.bot} joins its server`, line: "That takes a moment." };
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
