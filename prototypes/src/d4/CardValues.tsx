// The values on a bot's card on the overview: which of the nine, the tuning panel says. All of them are
// written as the balance always was, and wrap where the card is narrow.
import { VALUE_NAMES } from "../frame/page";
import { Badge } from "../shared/ui";
import { serverNameOf } from "../shared/world/jobs";
import type { Bot } from "../shared/world/types";
import { useReadable, useReadings, useSwitches, useTold } from "./told";
import { Said } from "./Values";

export function CardValues({ bot }: { bot: Bot }) {
  const { cards } = useSwitches();
  const ids = useReadable(bot, cards);
  const readings = useReadings(bot, ids ?? []);
  const { isHidden } = useTold(bot);
  if (ids === null) {
    return <Badge>{serverNameOf(bot)}</Badge>;
  }
  // Of a bot that isn't there: its state says so, and dashes would say no more.
  return readings.length === 0 || isHidden ? null : (
    <dl
      data-name="card-values"
      className="ml-auto flex flex-wrap items-end justify-end gap-x-4 gap-y-1"
    >
      {readings.map((reading) => (
        <div
          key={reading.id}
          data-name={reading.id === "balance" ? "balance" : `value-${reading.id}`}
          className="flex flex-col items-end"
        >
          <dt className="text-note text-muted-foreground">{VALUE_NAMES[reading.id]}</dt>
          <dd className="type-figure whitespace-nowrap">
            <Said
              bot={bot}
              reading={reading}
              label={VALUE_NAMES[reading.id]}
              form="figures"
              quiet
            />
          </dd>
        </div>
      ))}
    </dl>
  );
}
