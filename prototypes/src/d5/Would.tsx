// Before a rule is kept, wherever it's made: which of the lines shown it catches, and for whom it is.
import { useChatSwitches } from "../frame/chat";
import { count } from "../shared/format";
import type { How, Read } from "../shared/world/chatRules";
import { serverOf } from "../shared/world/jobs";
import type { ServerId } from "../shared/world/types";
import type { Would } from "./draft";
import { OneLine } from "./Line";
import { lookOf } from "./looks";
import { ofShown } from "./reads";

const FIT: Readonly<Record<How, readonly [one: string, many: string]>> = {
  start: ["begins so", "begin so"],
  whole: ["fits as a whole", "fit as a whole"],
  form: ["has this form", "have this form"],
};

/** What it would catch of `of`. `isWrong`: it can't be kept, so it catches nothing. */
export function WouldCatch({
  would: { lines, others },
  how,
  of,
  bot,
  isWrong,
}: {
  would: Would;
  how: How;
  of: readonly Read[];
  bot: string;
  isWrong: boolean;
}) {
  const [one, many] = FIT[how];
  return (
    <section
      data-name="would-catch"
      data-many={lines.length}
      data-of={of.length}
      aria-label="What it would catch"
      className="flex flex-col gap-1.5"
    >
      <p>
        <span className="font-semibold">{isWrong ? "No line" : ofShown(lines.length, of)}</span>{" "}
        {isWrong ? "while the rule isn't right." : `${lines.length === 1 ? one : many}.`}
        {isWrong || others.length === 0 ? null : (
          <span data-name="would-change">
            {" "}
            {count(others.length)} of them {others.length === 1 ? "is" : "are"} something else now:{" "}
            {[...new Set(others.map(({ gives }) => gives?.name))].join(", ")}.
          </span>
        )}
      </p>
      {isWrong ? null : (
        <>
          <Lines name="caught" label="Lines it would catch" lines={lines} bot={bot} />
          {others.length === 0 ? null : (
            <>
              <p className="font-semibold">Those that would change, as they are now</p>
              <Lines name="changing" label="Lines that would change" lines={others} bot={bot} />
            </>
          )}
        </>
      )}
    </section>
  );
}

/** A few lines, the newest first, in a box that scrolls. */
function Lines({
  name,
  label,
  lines,
  bot,
}: {
  name: string;
  label: string;
  lines: readonly Read[];
  bot: string;
}) {
  const allowed = useChatSwitches();
  return lines.length === 0 ? null : (
    <ol
      aria-label={label}
      // biome-ignore lint/a11y/noNoninteractiveTabindex: it scrolls, and has nothing to press in it
      tabIndex={0}
      className="flex max-h-32 flex-col gap-0.5 overflow-y-auto rounded-md bg-console-bg p-1 -outline-offset-2"
    >
      {lines.toReversed().map((read) => (
        <li key={read.id} data-name={name} className="[&>div]:p-0">
          <OneLine read={read} look={lookOf(read, allowed)} bot={bot} />
        </li>
      ))}
    </ol>
  );
}

/** For whom a rule is, said before it's kept. */
export const ForWhom = ({ server }: { server: ServerId }) => (
  <span data-name="for-whom" className="min-w-0 flex-1 text-note text-muted-foreground">
    For every bot on {serverOf(server).name}, for everyone in the fleet.
  </span>
);

/** The same for what somebody sets only for themself. */
export const ONLY_FOR_YOU = "Only for you, on this PC";

/** What a rule can't be kept for, or what has to be known before. */
export function Problem({ children }: { children: string | null }) {
  return (
    <p
      data-name="problem"
      aria-live="polite"
      className="text-note tone-destructive tone-word empty:hidden"
    >
      {children === "" ? null : children}
    </p>
  );
}
