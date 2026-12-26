// Option E (D6): the guide after the door, with what's done once and with no bot in it: how an account is
// handled, this PC's connections, and the way into the app. Its pages are the sheets the app has anyway, drawn
// as pages, as in A. Which one is open stands in the fake world, so closed in the middle the app comes back to
// it. "Later" puts one thing off and "Finish later" the rest: both are found again under "This PC", and the
// card in the app offers them once a bot runs.
import {
  type ComponentProps,
  createContext,
  type ReactNode,
  useContext,
  useEffect,
  useRef,
} from "react";
import { PageContext, type Sheet } from "../shared/Sheet";
import { StepHead } from "../shared/StepHead";
import { Button } from "../shared/ui";
import type { Optional, StartPage } from "../shared/world/setup";
import { useWorld } from "../shared/world/world";
import { GamePictures } from "./GamePictures";
import { HANDLED, Handled } from "./Linking";
import { PageFrame, type Stop } from "./Page";
import { progressOf } from "./progress";
import type { StageId } from "./Stages";
import { minecraftLine } from "./words";
import { YourMinecraft } from "./YourMinecraft";

const STAGE_OF: Readonly<Record<StartPage, StageId>> = {
  account: "account",
  minecraft: "this-pc",
  pictures: "this-pc",
  ready: "ready",
};
const TITLE_OF: Readonly<Record<StartPage, string>> = {
  account: "Your account",
  minecraft: "Your Minecraft",
  pictures: "Items as in Minecraft",
  ready: "Ready",
};

const GuideContext = createContext<{
  page: StartPage;
  onLater: (() => void) | null;
  leave: ReactNode;
}>({ page: "account", onLater: null, leave: null });

/** A sheet of the app as a page of the guide. */
function GuidePage({ name, title, footer, children }: ComponentProps<typeof Sheet>) {
  const { page, onLater, leave } = useContext(GuideContext);
  const { world } = useWorld();
  const stage = STAGE_OF[page];
  const stops: readonly Stop[] = (world.setup?.guide.pages ?? [])
    .filter((one) => STAGE_OF[one] === stage)
    .map((one) => ({ id: one, title: TITLE_OF[one] }));
  return (
    <PageFrame
      name={name}
      title={title}
      page={page}
      stops={stops}
      at={page}
      rail="stages"
      stage={stage}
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

export function StartGuide() {
  const { world, act } = useWorld();
  const { minecraft, hasPictures } = progressOf(world);
  const page = world.setup?.guide.page ?? "ready";
  const later = world.setup?.guide.later ?? [];
  const goTo = (next: StartPage) => act({ type: "setup", step: { do: "guide-page", page: next } });
  /** After `what`: the other one, unless it's done or put off already. */
  const next = (what: Optional) => () =>
    goTo(
      what === "minecraft" && !hasPictures && !later.includes("pictures") ? "pictures" : "ready",
    );
  const putOff = (what: Optional) => () => {
    act({ type: "setup", step: { do: "play-over" } });
    act({ type: "setup", step: { do: "later", what } });
    next(what)();
  };
  return (
    <GuideContext
      value={{
        page,
        // Once it's done there's nothing to put off.
        onLater:
          (page === "minecraft" && minecraft !== "works") || (page === "pictures" && !hasPictures)
            ? putOff(page)
            : null,
        leave:
          page === "ready" ? null : (
            <Button
              data-name="finish-later"
              variant="ghost"
              size="sm"
              className="-ml-2.5 self-start"
              onClick={() => act({ type: "setup", step: { do: "finish-guide", at: "left" } })}
            >
              Finish later
            </Button>
          ),
      }}
    >
      <PageContext value={GuidePage}>
        {page === "account" ? (
          <Account
            onNext={() => {
              act({ type: "setup", step: { do: "read" } });
              goTo("minecraft");
            }}
          />
        ) : page === "minecraft" ? (
          <YourMinecraft at={minecraft === "none" ? "which" : "test"} onClose={next("minecraft")} />
        ) : page === "pictures" ? (
          <GamePictures onClose={next("pictures")} />
        ) : (
          <Ready onSetUp={goTo} />
        )}
      </PageContext>
    </GuideContext>
  );
}

/** What was read before linking an account: here it's read once, before there's any bot. */
function Account({ onNext }: { onNext: () => void }) {
  return (
    <GuidePage
      name="guide-account"
      title="Your account"
      onClose={() => {}}
      footer={
        <Button data-name="next" size="lg" className="flex-1" onClick={onNext}>
          Next: this PC
        </Button>
      }
    >
      <StepHead title={HANDLED} line="You read this once. It stays under Accounts." />
      <Handled />
    </GuidePage>
  );
}

/** The last page: what's set, what was left and where it is, and the way into the app. */
function Ready({ onSetUp }: { onSetUp: (page: Optional) => void }) {
  const { world, act } = useWorld();
  const { setup, me } = world;
  const minecraft = setup?.minecraft ?? null;
  const pictures = setup?.pictures ?? null;
  const isAll = minecraft !== null && pictures !== null;
  const isBack = world.bots.length > 0;
  const open = useRef<HTMLButtonElement>(null);
  // Nothing on this page is asked: the one button goes on.
  useEffect(() => open.current?.focus({ preventScroll: true }), []);
  return (
    <GuidePage
      name="guide-ready"
      title="Ready"
      onClose={() => {}}
      footer={
        <Button
          ref={open}
          data-name="open-app"
          size="lg"
          className="flex-1"
          onClick={() => act({ type: "setup", step: { do: "finish-guide", at: "over" } })}
        >
          Open afkfleet
        </Button>
      }
    >
      <StepHead
        title={
          isAll
            ? `You're all set, ${me}`
            : isBack
              ? `That's enough for now, ${me}`
              : `That's enough to begin, ${me}`
        }
        line={
          isBack
            ? "Everything else is as you left it."
            : "All that's missing is a bot, and you add that in the app."
        }
      />
      <dl data-name="ready-summary" className="flex flex-col gap-1 surface-quiet p-3">
        <Line name="Your sign-in" is={`${me}, with 2FA`} />
        <Line
          name={TITLE_OF.minecraft}
          is={minecraft === null ? null : minecraftLine(minecraft)}
          onSetUp={() => onSetUp("minecraft")}
        />
        <Line
          name={TITLE_OF.pictures}
          is={pictures === null ? null : pictures === "declined" ? "The drawn ones" : "On"}
          onSetUp={() => onSetUp("pictures")}
        />
      </dl>
      <p data-name="found-again">
        {isAll
          ? "To change something: Profile, “This PC”."
          : `What you left for later is under Profile, “This PC”. The app reminds you${isBack ? "" : " once your bot runs"}.`}
      </p>
    </GuidePage>
  );
}

/** One thing: how it's set, or that it was left, with the way back to it. */
function Line({ name, is, onSetUp }: { name: string; is: string | null; onSetUp?: () => void }) {
  return (
    <div className="flex min-h-8 items-center justify-between gap-3">
      <dt className="min-w-0 text-muted-foreground">{name}</dt>
      <dd className="flex min-w-0 items-center gap-2 font-semibold">
        <span className="truncate">{is ?? "Later"}</span>
        {is !== null || onSetUp === undefined ? null : (
          <Button
            data-name="set-up-now"
            variant="outline"
            size="sm"
            aria-label={`Set it up now: ${name}`}
            onClick={onSetUp}
          >
            Now
          </Button>
        )}
      </dd>
    </div>
  );
}
