// The frame every page before the app has, the door's and the guide's after it. The card stays where it is and as
// high as it is from page to page, and what's longer scrolls in it. Beside it stands a rail with a few stages
// (Stages.tsx).
import { type ReactNode, useContext, useEffect, useLayoutEffect, useRef } from "react";
import { Logo, Wordmark } from "../shared/Brand";
import { arriveInOrder } from "../shared/motion/acts";
import { ScreenTitle } from "../shared/ui";
import type { Door } from "../shared/world/setup";
import { PassageContext, StageHere, type StageId, Stages } from "./Stages";
import { Travels } from "./Travels";

/** What the door's pages hand on to their frame. */
export interface Frame {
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

export function PageFrame({
  name,
  title,
  page,
  stops,
  at,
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
  /** Which stage `stops` are the pages of. */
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
  // Only what comes is seen coming: a page may show a secret, so nothing of it is left behind (D2-7).
  // biome-ignore lint/correctness/useExhaustiveDependencies: another page is a reason to come in anew
  useLayoutEffect(() => {
    if (body.current !== null) {
      arriveInOrder(body.current.children);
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
      <div className="m-auto flex h-[45rem] max-h-full w-full max-w-4xl items-stretch justify-center gap-6 p-4">
        <Stages {...here} brand={<Brand />} leave={leave} />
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
          <StageHere {...here} leave={leave} />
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

/** The name over every page. It comes here from the first screen, where it's large. */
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
