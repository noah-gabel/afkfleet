// The frame every page before the app has: the door's in each option, and in A and E the guide's after it. The
// card stays where it is and as high as it is from page to page, and what's longer scrolls in it. Beside it
// stands a rail: in A all the steps, in E a few stages (Stages.tsx). In the others the door's steps are short
// bars over the page; with the new first screens they're smaller, beside the name.
import { type ReactNode, useContext, useEffect, useLayoutEffect, useRef } from "react";
import { Logo, Wordmark } from "../shared/Brand";
import { arrive, arriveInOrder } from "../shared/motion/acts";
import { cx, ScreenTitle } from "../shared/ui";
import type { Door } from "../shared/world/setup";
import { useLively } from "./lively";
import { PassageContext, StageHere, type StageId, Stages, StopMark } from "./Stages";
import { Travels } from "./Travels";

/** What says where one is: every step in a rail, a few stages in one, or bars over the page, large or small. */
export type Rail = "steps" | "stages" | "bars" | "pips";

/** What the door's pages hand on to their frame. */
export interface Frame {
  rail: Rail;
  stops: readonly Stop[];
  /** Which of them the page belongs to. */
  at: string;
  page: string;
}
/** Changes what's typed and chosen at the door. */
export type Change = (change: Partial<Door>) => void;

export interface Stop {
  id: string;
  title: string;
}

const CONNECT: Stop = { id: "connect", title: "Connect" };
const LOG_IN: Stop = { id: "log-in", title: "Sign in" };

/**
 * The door's steps, a page each, which nobody can skip: `known` is whoever has a sign-in on that server
 * already.
 */
export const doorStops = (known: boolean): readonly Stop[] =>
  known
    ? [CONNECT, LOG_IN, { id: "six-digits", title: "Six digits" }]
    : [
        CONNECT,
        { id: "sign-in", title: "Your sign-in" },
        { id: "2fa", title: "2FA" },
        { id: "codes", title: "Recovery codes" },
      ];

/** A guide's steps: the door's, and what comes after it. */
export const guideStops = (known: boolean): readonly Stop[] => [
  ...doorStops(known),
  { id: "first-bot", title: "Your first bot" },
  { id: "where", title: "Where it plays" },
  { id: "what", title: "What it does" },
  { id: "starts", title: "It starts" },
  { id: "minecraft", title: "Your Minecraft" },
  { id: "pictures", title: "Items as in Minecraft" },
  { id: "ready", title: "Ready" },
];

/** The steps a page at the door counts itself among. */
export const stopsOf = (isKnown: boolean, rail: Rail): readonly Stop[] =>
  rail === "steps" ? guideStops(isKnown) : doorStops(isKnown);

export function PageFrame({
  name,
  title,
  page,
  stops,
  at,
  later = [],
  rail,
  stage = "joining",
  aside,
  leave,
  footer,
  children,
}: {
  /** What this page is called (`data-name`). */
  name: string;
  title: string;
  /** Another one is another page: what's on it comes in anew. */
  page: string;
  stops: readonly Stop[];
  /** Which of them this page belongs to. */
  at: string;
  /** The steps that were put off. */
  later?: readonly string[];
  rail: Rail;
  /** Option E: which stage `stops` are the pages of. */
  stage?: StageId;
  /** What stands at the title's right. */
  aside?: ReactNode;
  /** The way out of the guide, under its rail. */
  leave?: ReactNode;
  /** What stays at the page's foot, whatever is on it. */
  footer?: ReactNode;
  children: ReactNode;
}) {
  const index = stops.findIndex((stop) => stop.id === at);
  const body = useRef<HTMLDivElement>(null);
  const isLively = useLively();
  // Only what comes is seen coming: a page may show a secret, so nothing of it is left behind (D2-7).
  // biome-ignore lint/correctness/useExhaustiveDependencies: another page is a reason to come in anew
  useLayoutEffect(() => {
    if (body.current !== null) {
      if (isLively) {
        arriveInOrder(body.current.children);
      } else {
        arrive(body.current);
      }
    }
  }, [page]);
  const card = useRef<HTMLElement>(null);
  const passage = useContext(PassageContext);
  // Where it stood last: the app's window grows out of it (Welcome.tsx).
  useLayoutEffect(() => {
    const element = card.current;
    return () => {
      if (passage !== null && element !== null) {
        passage.card = element.getBoundingClientRect();
      }
    };
  }, [passage]);
  const had = useRef(false);
  // A button that turns into another one, or goes, takes the focus with it: then the page keeps it, so a
  // keyboard goes on from here and not from the window's start.
  useEffect(() => {
    if (had.current && document.activeElement === document.body) {
      card.current?.focus({ preventScroll: true });
    }
  });
  const here = { stage, page: index + 1, of: stops.length };
  return (
    <div className="@container/page flex h-full">
      <div
        className={cx(
          "m-auto flex h-[42rem] max-h-full w-full items-stretch justify-center gap-6 p-4",
          rail === "bars" || rail === "pips" ? "max-w-xl" : "max-w-4xl",
        )}
      >
        {rail === "stages" ? <Stages {...here} brand={<Brand />} leave={leave} /> : null}
        {rail === "steps" ? (
          <nav
            aria-label="The setup's steps"
            data-name="guide-rail"
            className="hidden w-48 shrink-0 flex-col gap-4 pt-5 @min-[40rem]/page:flex"
          >
            <Brand />
            <ol className="flex flex-col gap-0.5">
              {stops.map((stop, nth) => (
                <li
                  key={stop.id}
                  data-name="guide-stop"
                  aria-current={nth === index ? "step" : undefined}
                  className="flex h-7 items-center gap-2 text-muted-foreground aria-[current=step]:font-semibold aria-[current=step]:text-foreground"
                >
                  <StopMark
                    is={
                      later.includes(stop.id) && nth !== index
                        ? "later"
                        : nth < index
                          ? "done"
                          : nth === index
                            ? "now"
                            : "next"
                    }
                  />
                  {stop.title}
                  {nth < index ? (
                    <span className={later.includes(stop.id) ? "text-note" : "sr-only"}>
                      {later.includes(stop.id) ? "later" : ", done"}
                    </span>
                  ) : null}
                </li>
              ))}
            </ol>
            {leave}
          </nav>
        ) : null}
        <main
          ref={card}
          data-name={name}
          tabIndex={-1}
          onFocus={() => {
            had.current = true;
          }}
          onBlur={() => {
            had.current = false;
          }}
          className="relative m-0! flex w-full min-w-0 max-w-lg flex-col gap-4 surface-sheet p-5 outline-none"
        >
          {rail === "stages" ? <StageHere {...here} leave={leave} /> : null}
          {rail !== "pips" ? null : (
            <div className="flex items-center justify-between gap-3">
              <Brand />
              <span data-name="first-run-steps" className="flex gap-1">
                <span className="sr-only">
                  Page {index + 1} of {stops.length}
                </span>
                {stops.map((stop, nth) => (
                  <span
                    key={stop.id}
                    aria-hidden="true"
                    className={cx("h-1 w-4 rounded-full", nth <= index ? "bg-primary" : "bg-muted")}
                  />
                ))}
              </span>
            </div>
          )}
          {rail !== "bars" ? null : (
            <div className="flex items-center gap-3">
              <Brand />
              <span className="ml-auto text-note text-muted-foreground">
                {index + 1} of {stops.length}: {stops[index]?.title}
              </span>
            </div>
          )}
          {rail !== "bars" ? null : (
            <div data-name="first-run-steps" aria-hidden="true" className="flex gap-1">
              {stops.map((stop, nth) => (
                <span
                  key={stop.id}
                  className={cx(
                    "h-1 flex-1 rounded-full",
                    nth <= index ? "bg-primary" : "bg-muted",
                  )}
                />
              ))}
            </div>
          )}
          <div className="flex min-h-8 items-center justify-between gap-3">
            <ScreenTitle key={title}>{title}</ScreenTitle>
            {aside}
          </div>
          {/* Longer than the card and with nothing to press in it, it's a stop of the Tab key itself. Its
              outline lies in the room around it, where no text runs under it. */}
          <div
            ref={body}
            data-name="page-body"
            className="-mx-3 flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto rounded-sm px-3 pb-1 *:shrink-0"
          >
            {children}
          </div>
          {footer === undefined ? null : (
            <div className="-mx-5 flex gap-2 rule-t px-5 pt-4">{footer}</div>
          )}
        </main>
      </div>
    </div>
  );
}

/** The name over every page. With the new first screens it comes here from the first one, where it's large. */
const Brand = () => (
  <span className="flex items-center gap-2 text-base tracking-tight">
    <Travels name="mark">
      <Logo />
    </Travels>
    <Travels name="word">
      <Wordmark />
    </Travels>
  </span>
);
