// Option A (D6): the guide that goes on after the door, one step a page. Its pages are the sheets the app
// has anyway, drawn as pages: adding a bot, "Your Minecraft", the game's pictures. It holds only which of
// them is open. Where the bot is stands in the fake world, so closed and opened again it goes on there.
import { type ComponentProps, createContext, type ReactNode, useContext, useState } from "react";
import { PageContext, type Sheet } from "../shared/Sheet";
import { StepHead } from "../shared/StepHead";
import { Button, Panel } from "../shared/ui";
import { serverNameOf } from "../shared/world/jobs";
import type { Optional } from "../shared/world/setup";
import { useWorld } from "../shared/world/world";
import { AddBot } from "./AddBot";
import { GamePictures } from "./GamePictures";
import { GUIDE_STOPS, PageFrame } from "./Page";
import { progressOf, stepsLeft } from "./progress";
import { minecraftLine } from "./words";
import { YourMinecraft } from "./YourMinecraft";

type At = "bot" | Optional | "ready";

const GuideContext = createContext<{
  /** The rail's step. */
  stop: string;
  later: readonly string[];
  onLater: (() => void) | null;
  leave: ReactNode;
}>({ stop: "first-bot", later: [], onLater: null, leave: null });

/** A sheet of the app as a page of the guide. Each is as wide as a wide sheet, so none has to say so. */
function GuidePage({ name, title, footer, children }: ComponentProps<typeof Sheet>) {
  const { stop, later, onLater, leave } = useContext(GuideContext);
  return (
    <PageFrame
      name={name}
      title={title}
      page={stop}
      stops={GUIDE_STOPS}
      at={stop}
      later={later}
      hasRail
      leave={leave}
      {...(onLater === null
        ? {}
        : {
            aside: (
              <Button data-name="later" variant="outline" onClick={onLater}>
                Later
              </Button>
            ),
          })}
      footer={footer}
    >
      {children}
    </PageFrame>
  );
}

export function Guide() {
  const { world, act } = useWorld();
  const { bot, isAdded, waits, hasServer, isStarted, minecraft, hasPictures } = progressOf(world);
  const later = world.setup?.guide.later ?? [];
  const [at, setAt] = useState<At>(() =>
    !isStarted
      ? "bot"
      : minecraft === "none" && !later.includes("minecraft")
        ? "minecraft"
        : !hasPictures && !later.includes("pictures")
          ? "pictures"
          : "ready",
  );
  const leave = () => act({ type: "setup", step: { do: "guide", at: "left" } });
  const next = () => setAt(at === "minecraft" ? "pictures" : "ready");
  const putOff = (what: Optional) => () => {
    act({ type: "setup", step: { do: "play-over" } });
    act({ type: "setup", step: { do: "later", what } });
    next();
  };
  const stop =
    at !== "bot"
      ? at
      : hasServer && !isStarted
        ? "what"
        : isAdded && !waits
          ? "where"
          : "first-bot";
  return (
    <GuideContext
      value={{
        stop,
        later,
        // Once it's done there's nothing to put off.
        onLater:
          (at === "minecraft" && minecraft !== "works") || (at === "pictures" && !hasPictures)
            ? putOff(at)
            : null,
        leave:
          at === "ready" ? null : (
            <Button
              data-name="leave-guide"
              variant="ghost"
              size="sm"
              className="self-start"
              onClick={leave}
            >
              Leave the setup
            </Button>
          ),
      }}
    >
      <PageContext value={GuidePage}>
        {at === "bot" ? (
          <AddBot bot={bot} inGuide onClose={leave} onStarted={() => setAt("minecraft")} />
        ) : at === "minecraft" ? (
          <YourMinecraft onClose={next} />
        ) : at === "pictures" ? (
          <GamePictures onClose={next} />
        ) : (
          <Ready />
        )}
      </PageContext>
    </GuideContext>
  );
}

/** The last page: what runs, what was put off, and where all of it is from now on. */
function Ready() {
  const { world, act } = useWorld();
  const { setup } = world;
  const bot = world.bots.find((one) => one.name === progressOf(world).bot);
  const pictures = setup?.pictures ?? null;
  return (
    <GuidePage
      name="guide-ready"
      title="Ready"
      onClose={() => {}}
      footer={
        <Button
          data-name="open-app"
          size="lg"
          className="flex-1"
          onClick={() => act({ type: "setup", step: { do: "guide", at: "over" } })}
        >
          Open afkfleet
        </Button>
      }
    >
      <StepHead
        title={
          bot === undefined
            ? "You're set up"
            : bot.state === "online"
              ? `${bot.name} is online on ${serverNameOf(bot)}`
              : `${bot.name} joins ${serverNameOf(bot)}`
        }
        line="It goes on when you close afkfleet, or turn this PC off."
      />
      <dl data-name="ready-summary" className="flex flex-col gap-2 surface-quiet p-3">
        <Line
          name="Your Minecraft"
          is={setup?.minecraft == null ? "Later" : minecraftLine(setup.minecraft)}
        />
        <Line
          name="The game's pictures"
          is={pictures === null ? "Later" : pictures === "declined" ? "The drawn ones" : "On"}
        />
      </dl>
      <p>Both are under Profile, “This PC”, whenever you want them.</p>
    </GuidePage>
  );
}

function Line({ name, is }: { name: string; is: string }) {
  return (
    <div className="flex items-baseline justify-between gap-3">
      <dt className="text-muted-foreground">{name}</dt>
      <dd className="min-w-0 truncate font-semibold">{is}</dd>
    </div>
  );
}

/** On the overview, once the guide was left early: the way back into it. */
export function BackIntoGuide() {
  const { world, act } = useWorld();
  const { bot, waits } = progressOf(world);
  const left = stepsLeft(world);
  if (world.setup?.guide.at !== "left") {
    return null;
  }
  const guide = (at: "on" | "over") => () => act({ type: "setup", step: { do: "guide", at } });
  return (
    <Panel
      name="back-into-guide"
      title={
        left === 0
          ? "The setup is done"
          : `Go on with the setup: ${left} ${left === 1 ? "step" : "steps"} left`
      }
    >
      <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
        <p className="min-w-0 flex-1 basis-56 text-muted-foreground">
          {waits
            ? `${bot} waits for an admin. The setup goes on once it's approved.`
            : "It goes on where you left it."}
        </p>
        <div className="flex gap-2">
          <Button data-name="go-on-with-guide" onClick={guide("on")}>
            Go on
          </Button>
          <Button data-name="drop-guide" variant="outline" onClick={guide("over")}>
            Put it away
          </Button>
        </div>
      </div>
    </Panel>
  );
}
