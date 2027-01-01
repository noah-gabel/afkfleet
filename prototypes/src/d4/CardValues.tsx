// What a bot's card on the overview shows of the server's sidebar: its balance (D4-4).
import { ON_A_CARD } from "../frame/page";
import { Badge } from "../shared/ui";
import { serverNameOf } from "../shared/world/jobs";
import type { Bot } from "../shared/world/types";
import { useReadable, useReadings, useTold } from "./told";
import { Said, VALUE_NAMES } from "./Values";

export function CardValues({ bot }: { bot: Bot }) {
  const ids = useReadable(bot, ON_A_CARD);
  const readings = useReadings(bot, ids ?? []);
  const { isHidden } = useTold(bot);
  // Of a bot that isn't there: its state says so, and dashes would say no more.
  if (isHidden) {
    return null;
  }
  if (ids === null) {
    return <Badge>{serverNameOf(bot)}</Badge>;
  }
  return readings.length === 0 ? null : (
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
