// Option A (D6): the guide that goes on after the door, one step a page. Its pages are the sheets the app
// has anyway, drawn as pages: adding a bot, "Your Minecraft", how items look; between them one that shows the
// bot start, or wait for an admin. It holds only which of them is open. Where the bot is stands in the fake
// world, so closed and opened again it goes on there.
import {
  type ComponentProps,
  createContext,
  type ReactNode,
  useContext,
  useEffect,
  useState,
} from "react";
import { stateOf } from "../shared/bot/state";
import { BotTile } from "../shared/icons";
import { PageContext, type Sheet } from "../shared/Sheet";
import { StepHead } from "../shared/StepHead";
import { Button, Panel, StatusLine } from "../shared/ui";
import { serverNameOf } from "../shared/world/jobs";
import type { Optional } from "../shared/world/setup";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { AddBot } from "./AddBot";
import { GamePictures } from "./GamePictures";
import { approversLine } from "./Linking";
import { WasRefused } from "./NotYet";
import { guideStops, PageFrame } from "./Page";
import { progressOf, stepsLeft } from "./progress";
import { GOES_ON, minecraftLine, startsLater } from "./words";
import { YourMinecraft } from "./YourMinecraft";

type At = "bot" | "starts" | Optional | "ready";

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
  const { world } = useWorld();
  return (
    <PageFrame
      name={name}
      title={title}
      page={stop}
      stops={guideStops(world.setup?.role === "Owner")}
      at={stop}
      later={later}
      rail="steps"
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
  const { bot, isAdded, hasServer, isStarted, waits, minecraft, hasPictures } = progressOf(world);
  const later = world.setup?.guide.later ?? [];
  /** What's left once the bot is started. */
  const rest: At =
    minecraft === "none" && !later.includes("minecraft")
      ? "minecraft"
      : !hasPictures && !later.includes("pictures")
        ? "pictures"
        : "ready";
  const [at, setAt] = useState<At>(() => (!isStarted ? "bot" : waits ? "starts" : rest));
  /** The first bot was refused and is gone: the next one begins at Microsoft's code. */
  const [again, setAgain] = useState(false);
  const addAgain = () => {
    setAgain(true);
    setAt("bot");
  };
  const leave = () => act({ type: "setup", step: { do: "guide", at: "left" } });
  const next = () => setAt(at === "minecraft" ? "pictures" : "ready");
  const putOff = (what: Optional) => () => {
    act({ type: "setup", step: { do: "play-over" } });
    act({ type: "setup", step: { do: "later", what } });
    next();
  };
  const stop =
    at !== "bot" ? at : hasServer && !isStarted ? "what" : isAdded ? "where" : "first-bot";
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
          <AddBot
            bot={bot}
            inGuide
            again={again}
            onClose={leave}
            onStarted={() => setAt("starts")}
          />
        ) : at === "starts" ? (
          <Starts next={rest} onNext={() => setAt(rest)} onAgain={addAgain} />
        ) : at === "minecraft" ? (
          <YourMinecraft onClose={next} />
        ) : at === "pictures" ? (
          <GamePictures onClose={next} />
        ) : (
          <Ready onAgain={addAgain} />
        )}
      </PageContext>
    </GuideContext>
  );
}

const NEXT: Readonly<Record<string, string>> = {
  minecraft: "Next: your own Minecraft",
  pictures: "Next: how items look",
  ready: "Next",
};

/** How the bot is, before anything else is asked: it joins, it's online, or it waits for an admin. */
function BotNow({ bot, onAgain }: { bot: Bot; onAgain: () => void }) {
  const { world } = useWorld();
  const server = serverNameOf(bot);
  if (bot.state === "refused") {
    return (
      <>
        <StepHead key="refused" title={`${bot.name} was refused`} />
        <WasRefused bot={bot} onAgain={onAgain} />
      </>
    );
  }
  if (bot.state === "approval") {
    return (
      <>
        <StepHead
          key="waits"
          title={`${bot.name} waits for an admin`}
          line={startsLater(bot.name)}
        />
        <p>Ask {approversLine(world)} to approve it. That can take minutes, or a day.</p>
      </>
    );
  }
  return (
    <StepHead
      key="starts"
      title={
        bot.state === "online"
          ? `${bot.name} is online on ${server}`
          : `${bot.name} joins ${server}…`
      }
      line={GOES_ON}
    />
  );
}

/** Right after Start: the bot itself, with its state as everywhere else in the app. */
function Starts({
  next,
  onNext,
  onAgain,
}: {
  next: At;
  onNext: () => void;
  /** Back to adding one. */
  onAgain: () => void;
}) {
  const { world, act } = useWorld();
  const bot = world.bots.find((one) => one.name === progressOf(world).bot);
  const isGone = bot === undefined;
  useEffect(() => {
    if (isGone) {
      onAgain();
    }
  }, [isGone, onAgain]);
  if (bot === undefined) {
    return null;
  }
  const { word, tone } = stateOf(bot);
  return (
    <GuidePage
      name="guide-starts"
      title="It starts"
      onClose={() => {}}
      footer={
        <Button
          data-name="next"
          // Refused, what to do about it comes first.
          variant={bot.state === "refused" ? "outline" : "default"}
          size="lg"
          className="flex-1"
          onClick={onNext}
        >
          {NEXT[next]}
        </Button>
      }
    >
      <div data-name="started-bot" className="flex items-center gap-3 surface-quiet p-3">
        <BotTile name={bot.name} colour={bot.tile} size="lg" />
        <span className="flex min-w-0 flex-col">
          <span className="font-mono text-base font-semibold">{bot.name}</span>
          <StatusLine tone={tone}>{word}</StatusLine>
        </span>
      </div>
      <BotNow
        bot={bot}
        onAgain={() => {
          act({ type: "setup", step: { do: "remove", bot: bot.name } });
          onAgain();
        }}
      />
    </GuidePage>
  );
}

/** The last page: what runs, what was put off, and where all of it is from now on. */
function Ready({ onAgain }: { onAgain: () => void }) {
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
      {bot === undefined ? (
        <StepHead title="You have no bot yet" line="Add one in the app whenever you like." />
      ) : (
        <BotNow
          bot={bot}
          onAgain={() => {
            act({ type: "setup", step: { do: "remove", bot: bot.name } });
            onAgain();
          }}
        />
      )}
      <dl data-name="ready-summary" className="flex flex-col gap-2 surface-quiet p-3">
        <Line
          name="Your Minecraft"
          is={setup?.minecraft == null ? "Later" : minecraftLine(setup.minecraft)}
        />
        <Line
          name="Items as in Minecraft"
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
  const { bot, waits, refusedBy } = progressOf(world);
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
          {refusedBy !== null
            ? `${refusedBy} refused ${bot}. The setup says what to do.`
            : waits
              ? `${bot} waits for an admin and starts by itself. The rest of the setup goes on meanwhile.`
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
