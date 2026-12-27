// The guide after the door (D6), with what's done once and with no bot in it: how an account is handled, and
// this PC's connections. Its pages are the sheets the app has anyway, drawn as pages. Which one is open stands
// in the fake world, so closed in the middle the app comes back to it. The page about the account can't be put
// off (D6-9). From then on "Later" puts one thing off and "Finish later" the rest: both are found again under
// "This PC", and the card in the app offers them once a bot runs. The answer on the last page leads straight
// into the app (D6-8).
import { type ComponentProps, createContext, type ReactNode, useContext } from "react";
import { PageContext, type Sheet } from "../shared/Sheet";
import { Button } from "../shared/ui";
import type { Optional, StartPage } from "../shared/world/setup";
import { useWorld } from "../shared/world/world";
import { GamePictures } from "./GamePictures";
import { HANDLED, Handled } from "./Linking";
import { PageFrame, type Stop } from "./Page";
import { progressOf } from "./progress";
import type { StageId } from "./Stages";
import { YourMinecraft } from "./YourMinecraft";

const PAGES: readonly (Stop & { id: StartPage; stage: StageId })[] = [
  { id: "account", stage: "account", title: "Your account" },
  { id: "minecraft", stage: "this-pc", title: "Your Minecraft" },
  { id: "pictures", stage: "this-pc", title: "Items as in Minecraft" },
];

const GuideContext = createContext<{
  page: StartPage;
  onLater: (() => void) | null;
  leave: ReactNode;
}>({ page: "account", onLater: null, leave: null });

/** A sheet of the app as a page of the guide. */
function GuidePage({ name, title, footer, children }: ComponentProps<typeof Sheet>) {
  const { page, onLater, leave } = useContext(GuideContext);
  const stage = PAGES.find((one) => one.id === page)?.stage ?? "this-pc";
  return (
    <PageFrame
      name={name}
      title={title}
      page={page}
      stops={PAGES.filter((one) => one.stage === stage)}
      at={page}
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
  const page = world.setup?.guide.page ?? "account";
  const goTo = (next: StartPage) => act({ type: "setup", step: { do: "guide-page", page: next } });
  const finish = (at: "left" | "over") => act({ type: "setup", step: { do: "finish-guide", at } });
  /** After `what`: the other connection, and after that one the app. */
  const next = (what: Optional) => (what === "minecraft" ? goTo("pictures") : finish("over"));
  const putOff = (what: Optional) => () => {
    act({ type: "setup", step: { do: "play-over" } });
    act({ type: "setup", step: { do: "later", what } });
    next(what);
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
          page === "account" ? null : (
            <div className="flex flex-col items-start gap-0.5">
              <Button
                data-name="finish-later"
                variant="ghost"
                size="sm"
                className="-ml-2.5"
                onClick={() => finish("left")}
              >
                Finish later
              </Button>
              {/* Beside "Later", which puts off one thing. */}
              <p data-name="what-finish-later-does" className="text-note text-muted-foreground">
                Leaves the guide. The rest waits under Profile.
              </p>
            </div>
          ),
      }}
    >
      <PageContext value={GuidePage}>
        {page === "account" ? (
          <Account onNext={() => goTo("minecraft")} />
        ) : page === "minecraft" ? (
          <YourMinecraft
            at={minecraft === "none" ? "which" : "test"}
            onClose={() => next("minecraft")}
          />
        ) : (
          <GamePictures done="Open afkfleet" onClose={() => next("pictures")} />
        )}
      </PageContext>
    </GuideContext>
  );
}

/** What everybody has seen before they hand over an account: here, before there's any bot. */
function Account({ onNext }: { onNext: () => void }) {
  return (
    <GuidePage
      name="guide-account"
      title={HANDLED}
      onClose={() => {}}
      footer={
        <Button data-name="next" size="lg" className="flex-1" onClick={onNext}>
          Next: this PC
        </Button>
      }
    >
      <div className="flex flex-col gap-1.5">
        <Handled />
        <p className="text-note text-muted-foreground">It stays under Accounts, to read again.</p>
      </div>
    </GuidePage>
  );
}
