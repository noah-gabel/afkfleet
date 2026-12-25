// Option B (D6): "Getting started" on the overview, five lines. Each opens the same screen or sheet as ever
// after, and is ticked by what there is, not by hand. The next line that can be done has the button in the
// accent. Once the first three are done the list goes, but only on the next visit: nothing goes away under
// the pointer (D2-8). "Getting started" in Profile brings it back.
import { useState } from "react";
import { useShell } from "../shared/shell";
import { Button, cx, Panel } from "../shared/ui";
import { useWorld } from "../shared/world/world";
import { GamePictures } from "./GamePictures";
import { StopMark } from "./Page";
import { isBotDone, progressOf } from "./progress";
import { YourMinecraft } from "./YourMinecraft";

export function GettingStarted() {
  const { world, act } = useWorld();
  const { openLink, openSetup } = useShell();
  const list = world.setup?.list ?? "away";
  const [wasDone] = useState(() => isBotDone(world));
  const [open, setOpen] = useState<"minecraft" | "pictures" | null>(null);
  const progress = progressOf(world);
  const { bot, isAdded, waits, hasServer, isStarted, minecraft, hasPictures } = progress;
  if (list === "away" || (list === "itself" && wasDone)) {
    return null;
  }
  const goOn = () => bot !== null && openSetup?.(bot);
  const next = !isAdded ? (waits ? null : "add") : !hasServer ? "where" : !isStarted ? "job" : null;
  const lines: readonly LineIs[] = [
    {
      name: "add-line",
      title: waits ? `Waiting for an admin to approve ${bot}` : "Add a bot",
      about: waits
        ? "Nothing to do for you: the next line is yours once that's done"
        : "Sign in with the Minecraft account it plays on",
      is: isAdded ? "done" : waits ? "waits" : "open",
      press: openLink,
      verb: "Add a bot",
    },
    {
      name: "where-line",
      title: "Say where it plays",
      about: "HugoSMP, or any other server",
      is: hasServer ? "done" : isAdded ? "open" : "quiet",
      press: goOn,
      verb: "Choose",
    },
    {
      name: "job-line",
      title: "Give it a job and start it",
      about: "AFK, or one of the others",
      is: isStarted ? "done" : hasServer ? "open" : "quiet",
      press: goOn,
      verb: "Choose",
    },
    {
      name: "minecraft-line",
      title: "Play as your bot in your own Minecraft",
      about:
        minecraft === "untested"
          ? "Set up, not tested yet"
          : "Your game joins your bot through this PC",
      optional: true,
      is: minecraft === "works" ? "done" : waits ? "quiet" : "open",
      press: () => setOpen("minecraft"),
      verb: minecraft === "untested" ? "Test it" : "Set it up",
    },
    {
      name: "pictures-line",
      title: "Show the game's own pictures",
      about: "In place of the ones afkfleet draws",
      optional: true,
      is: hasPictures ? "done" : waits ? "quiet" : "open",
      press: () => setOpen("pictures"),
      verb: "Look",
    },
  ];
  return (
    <Panel
      name="getting-started"
      title="Getting started"
      aside={
        <Button
          data-name="put-list-away"
          variant="ghost"
          size="sm"
          onClick={() => act({ type: "setup", step: { do: "list", is: "away" } })}
        >
          Put it away
        </Button>
      }
    >
      <ol className="flex flex-col">
        {lines.map((line, at) => (
          <Line
            key={line.name}
            {...line}
            isNext={line.name === `${next}-line`}
            isFirst={at === 0}
          />
        ))}
      </ol>
      {isStarted ? (
        <p data-name="list-goes" className="rule-t pt-2.5 text-note text-muted-foreground">
          Your bot is set up, so this list won't be here next time. “Getting started” in Profile
          brings it back.
        </p>
      ) : null}
      {open === "minecraft" ? (
        <YourMinecraft testing={minecraft === "untested"} onClose={() => setOpen(null)} />
      ) : null}
      {open === "pictures" ? <GamePictures onClose={() => setOpen(null)} /> : null}
    </Panel>
  );
}

interface LineIs {
  name: string;
  title: string;
  about: string;
  optional?: boolean;
  /** `quiet`: not its turn yet. `waits`: someone else has to do something. */
  is: "done" | "open" | "quiet" | "waits";
  press: () => void;
  /** What its button says. */
  verb: string;
}

function Line({
  name,
  title,
  about,
  optional = false,
  is,
  press,
  verb,
  isNext,
  isFirst,
}: LineIs & { isNext: boolean; isFirst: boolean }) {
  return (
    <li
      data-name={name}
      className={cx("flex min-h-12 items-center gap-3 py-1.5", isFirst ? null : "rule-t")}
    >
      <StopMark is={is === "done" ? "done" : isNext || is === "waits" ? "now" : "next"} />
      <span className="flex min-w-0 flex-1 flex-col">
        <span
          className={is === "quiet" || is === "done" ? "text-muted-foreground" : "font-semibold"}
        >
          {optional ? <span className="font-normal">If you like: </span> : null}
          {title}
          {is === "done" ? <span className="sr-only">, done</span> : null}
        </span>
        {is === "done" ? null : <span className="text-note text-muted-foreground">{about}</span>}
      </span>
      {is === "open" ? (
        <Button
          size="sm"
          variant={isNext ? "default" : "outline"}
          aria-label={verb === title ? title : `${verb}: ${title}`}
          onClick={press}
        >
          {verb}
        </Button>
      ) : null}
    </li>
  );
}
