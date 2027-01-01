// The lines a preset reads from the server's sidebar, as the server writes them (D4-3). One that can't be read
// for certain shows the server's own text and is quieter, as is one that's words and no number, and one whose
// label isn't there shows a dash and says why. A server may write as much as it likes: a value has room for so
// many letters, and the rest is behind its "?".
import { CircleHelpIcon } from "lucide-react";
import type { ReactNode } from "react";
import { ON_THE_PAGE, type ValueId } from "../frame/page";
import { useAppWindow, useTip } from "../frame/window";
import { money } from "../shared/format";
import { Rolling } from "../shared/motion/Rolling";
import { useComing } from "../shared/motion/useComing";
import { cx } from "../shared/ui";
import { wasAsked } from "../shared/world/change";
import { isLost, type Reading } from "../shared/world/facts";
import { serverNameOf } from "../shared/world/jobs";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { FADED, missingWords, useReadable, useReadings, useTold } from "./told";

/** `figures`: large, under their names, for a card. `line`: small, in a row, for the page's band. */
type Form = "figures" | "line";

/** What the app calls each of them. */
export const VALUE_NAMES: Readonly<Record<ValueId, string>> = {
  balance: "Balance",
  gems: "Gems",
  stars: "Stars",
  kills: "Kills",
  deaths: "Deaths",
  clan: "Clan",
  ping: "Ping",
  keyall: "Keyall",
  played: "Play time",
};

/** How much of a server's text is in sight. */
const MOST = 24;
/** The values that are words of the server's or a player's, and no number. */
const WORDS: readonly ValueId[] = ["clan"];

const cut = (text: string) =>
  text.length <= MOST ? text : `${text.slice(0, MOST - 1).trimEnd()}…`;

/** The ones on the bot's page, in one row. */
export function Values({ bot }: { bot: Bot }) {
  const ids = useReadable(bot, ON_THE_PAGE);
  const readings = useReadings(bot, ids ?? []);
  const { isLast, areValuesLast } = useTold(bot);
  if (ids === null) {
    return (
      <p data-name="no-values" className="text-note text-muted-foreground">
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
      className={cx(areValuesLast && FADED, "flex flex-wrap items-baseline gap-x-4 gap-y-0.5")}
    >
      {readings.map((reading) => (
        <Value key={reading.id} bot={bot} reading={reading} />
      ))}
    </dl>
  );
}

function Value({ bot, reading }: { bot: Bot; reading: Reading }) {
  const { id } = reading;
  return (
    <div data-name={`value-${id}`} className="flex items-baseline gap-1.5">
      <dt className="text-note text-muted-foreground">{VALUE_NAMES[id]}</dt>
      <dd className="flex items-baseline gap-2 font-mono text-xs font-semibold whitespace-nowrap">
        <Said bot={bot} reading={reading} label={VALUE_NAMES[id]} form="line" />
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
  const quieter = "font-normal text-muted-foreground";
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

/** What just came to a balance or left it, beside it for a moment. */
function Moved({ amount }: { amount: number }) {
  const words = useComing<HTMLSpanElement>();
  return (
    <span
      ref={words}
      className={cx("text-note", amount > 0 ? "tone-success tone-word" : "text-muted-foreground")}
    >
      {amount > 0 ? "+" : "−"}
      {money(Math.abs(amount))}
    </span>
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
