// The lines a preset reads from the server's sidebar, as the server writes them, in every option: which of
// them show is the tuning panel's. One that can't be read for certain shows the server's own text and is
// quieter, as is one that's words and no number, and one whose label isn't there shows a dash and says why. A
// server may write as much as it likes: a value has room for so many letters, and the rest is behind its "?".
import { CircleHelpIcon } from "lucide-react";
import type { ReactNode } from "react";
import { VALUE_NAMES, type ValueId } from "../frame/page";
import { useAppWindow, useTip } from "../frame/window";
import { Moved } from "../shared/bot/BotPage";
import { money } from "../shared/format";
import { Rolling } from "../shared/motion/Rolling";
import { cx } from "../shared/ui";
import { wasAsked } from "../shared/world/change";
import { isLost, type Reading } from "../shared/world/facts";
import { serverNameOf } from "../shared/world/jobs";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { FADED, missingWords, useReadable, useReadings, useSwitches, useTold } from "./told";

/** `figures`: large, under their names, for a card. `line`: small, in a row, for a band. `sidebar`: a list. */
type Form = "figures" | "line" | "sidebar";

/** How much of a server's text is in sight. */
const MOST = 24;
/** The values that are words of the server's or a player's, and no number. */
const WORDS: readonly ValueId[] = ["clan"];

const cut = (text: string) =>
  text.length <= MOST ? text : `${text.slice(0, MOST - 1).trimEnd()}…`;

export function Values({ bot, form }: { bot: Bot; form: Form }) {
  const ids = useReadable(bot, useSwitches().values);
  const readings = useReadings(bot, ids ?? []);
  const { isLast, areValuesLast } = useTold(bot);
  if (ids === null) {
    return (
      <p
        data-name="no-values"
        className={cx("text-note", form !== "sidebar" && "text-muted-foreground")}
      >
        No values: {serverNameOf(bot)} has no preset that reads its sidebar.
      </p>
    );
  }
  if (ids.length === 0) {
    return null;
  }
  return (
    <dl
      data-name="values"
      data-last={isLast || undefined}
      className={cx(
        areValuesLast && FADED[form === "sidebar" ? "stage" : "page"],
        form === "figures" && "flex flex-wrap items-start gap-x-6 gap-y-2",
        form === "line" && "flex flex-wrap items-baseline gap-x-4 gap-y-0.5",
        form === "sidebar" && "grid",
        form === "sidebar" &&
          readings.length > 6 &&
          "[@container_stage_(height<25rem)]:grid-cols-2",
      )}
    >
      {readings.map((reading) => (
        <Value key={reading.id} bot={bot} reading={reading} form={form} />
      ))}
    </dl>
  );
}

function Value({ bot, reading, form }: { bot: Bot; reading: Reading; form: Form }) {
  const { id } = reading;
  return (
    <div
      data-name={`value-${id}`}
      className={cx(
        form === "line" && "flex items-baseline gap-1.5",
        // What a sale brings stands beside it for a moment, and has its room from the start.
        form === "figures" && id === "balance" && "min-w-40",
        form === "sidebar" && "flex min-h-5.5 items-center justify-between gap-4 px-2 text-xs",
      )}
    >
      <dt className={cx("text-note", form === "sidebar" ? "shrink-0" : "text-muted-foreground")}>
        {VALUE_NAMES[id]}
      </dt>
      <dd
        className={cx(
          "flex items-baseline gap-2",
          // A server's own text may be longer than the sidebar is wide.
          form === "sidebar" ? "min-w-0 justify-end text-right break-words" : "whitespace-nowrap",
          form === "figures" ? "type-figure" : "font-mono text-xs font-semibold",
        )}
      >
        <Said bot={bot} reading={reading} label={VALUE_NAMES[id]} form={form} />
      </dd>
    </div>
  );
}

/** A line's value alone. `quiet`: without what just came to it. */
export function Said({
  bot,
  reading,
  label,
  form,
  quiet = false,
}: {
  bot: Bot;
  reading: Reading;
  label: string;
  form: Form;
  quiet?: boolean;
}) {
  const { world } = useWorld();
  const quieter = form === "sidebar" ? "font-normal italic" : "font-normal text-muted-foreground";
  const words = cx("min-w-0 font-sans", quieter, form === "figures" && "text-sm");
  switch (reading.is) {
    case "read":
      return reading.id === "balance" ? (
        <>
          <Rolling value={bot.balance} own={wasAsked(world, [bot])} format={money} />
          {quiet ? null : <JustMoved bot={bot} />}
        </>
      ) : !WORDS.includes(reading.id) ? (
        reading.text
      ) : reading.text.length <= MOST ? (
        <span className={words}>{reading.text}</span>
      ) : (
        <Reason says={reading.text} why={`All of it, as the server writes it: “${reading.text}”`}>
          <span className={words}>{cut(reading.text)}</span>
        </Reason>
      );
    case "unread":
      return (
        <Reason
          says={`${reading.text}, the server's own text`}
          why={
            reading.text.length <= MOST
              ? "It can't be read for certain: this is the server's own text"
              : `It can't be read for certain. The server's own text: “${reading.text}”`
          }
        >
          <span className={words}>{cut(reading.text)}</span>
        </Reason>
      );
    case "missing":
      return (
        <Reason says={missingWords(bot, label)} why={missingWords(bot, label)}>
          <span className={quieter}>–</span>
        </Reason>
      );
    case "unknown":
      return (
        <span className={quieter}>
          <span className="sr-only">not known</span>
          <span aria-hidden="true">–</span>
        </span>
      );
  }
}

/** What a small mark says when it's pointed at or reached by the keys. */
function Reason({ says, why, children }: { says: string; why: string; children: ReactNode }) {
  const tip = useTip();
  const { note } = useAppWindow();
  return (
    <button
      type="button"
      data-name="value-reason"
      aria-label={says}
      onClick={() => note(why.endsWith("”") ? why : `${why}.`)}
      className="inline-flex min-w-0 items-center gap-1 rounded-sm text-left"
      {...tip(why, "bottom")}
    >
      {children}
      <CircleHelpIcon aria-hidden className="size-3.5 shrink-0 opacity-80" />
    </button>
  );
}

/** What just came to the balance, for four real seconds. How much went out is for who manages the bot. */
function JustMoved({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  const moved = bot.turns?.moved ?? null;
  // Without a connection the clock stands still, and it would never go.
  return moved !== null &&
    !isLost(world) &&
    moved.amount > 0 &&
    world.clock - moved.at < 4 * world.speed ? (
    <Moved amount={moved.amount} />
  ) : null;
}
