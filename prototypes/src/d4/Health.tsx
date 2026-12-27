// Health and hunger as the page has them, in every option: ten hearts and ten drumsticks against the most
// the server gives, and what isn't known says so and is never a zero.
import { VitalRow } from "../shared/bot/Vitals";
import { cx } from "../shared/ui";
import type { Bot } from "../shared/world/types";
import { type BotTold, quietWords } from "./told";

/** In the place of all a bot has, while there's nothing to show of it. */
export function NotOnline({ bot, told }: { bot: Bot; told: BotTold }) {
  return (
    <p
      data-name={told.quiet === "never-online" ? "never-online" : "not-online"}
      className="text-muted-foreground"
    >
      {quietWords(told, bot)}
    </p>
  );
}

export function Health({
  bot,
  told: { body, bodyIs, quiet, isLast },
  wide = false,
  nameless = false,
}: {
  bot: Bot;
  told: BotTold;
  /** The two beside each other, where a line is all there is. */
  wide?: boolean;
  /** Without their names, which are still said. */
  nameless?: boolean;
}) {
  // For ten seconds what it was is as good as known, as in a slot; and all of a page that's the last known is.
  const isKnown = body !== null && (bodyIs === "known" || bodyIs === "kept" || isLast);
  const faded = quiet !== null || bodyIs === "kept";
  const row = { faded, nameless };
  return (
    <section
      data-name="vitals"
      data-last={isLast || undefined}
      aria-label={`Health and hunger of ${bot.name}`}
      className={cx("flex", wide ? "flex-wrap gap-x-5 gap-y-1" : "flex-col gap-1")}
    >
      <VitalRow
        kind="health"
        value={isKnown ? body.health : null}
        most={body?.most ?? 20}
        {...row}
      />
      <VitalRow kind="hunger" value={isKnown ? body.hunger : null} {...row} />
    </section>
  );
}
