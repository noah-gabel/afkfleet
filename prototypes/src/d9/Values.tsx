// A preset's values to read, part by part, as every preset's screen shows them. `extra` is what the screen
// adds to one: who corrected it and the way back, or nothing.
import { type ReactNode, useEffect, useRef } from "react";
import { cx, Panel } from "../shared/ui";
import {
  DETAILS,
  type DetailGroup,
  type DetailKey,
  type Details,
  detailOf,
  GROUPS,
} from "../shared/world/presets";
import { Value } from "./Value";

const LEFT: readonly DetailGroup[] = ["selling", "sidebar"];
const RIGHT: readonly DetailGroup[] = ["paying", "commands", "elsewhere"];

export function Values({
  details,
  focus = null,
  extra = () => null,
  foot = () => null,
}: {
  details: Details;
  /** The value the person came for: it's brought into view. */
  focus?: DetailKey | null;
  /** What stands beside a value and under it. */
  extra?: (key: DetailKey) => ReactNode;
  /** What stands at the end of a part. */
  foot?: (group: DetailGroup) => ReactNode;
}) {
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (focus !== null) {
      box.current?.querySelector(`[data-value="${focus}"]`)?.scrollIntoView({ block: "center" });
    }
  }, [focus]);
  const column = (groups: readonly DetailGroup[]) => (
    <div className="flex min-w-0 flex-col gap-cards">
      {groups.map((group) => (
        <Panel key={group} name={`values-${group}`} title={GROUPS[group].title}>
          <dl className="-my-1 rule-y">
            {DETAILS.filter((one) => one.group === group).map(({ key, label }) => (
              <div key={key} data-name="preset-value" data-value={key} className="relative py-2">
                <dt className="text-note text-muted-foreground">{label}</dt>
                <dd
                  className={cx(
                    "flex flex-wrap items-start justify-between gap-x-3 gap-y-1.5",
                    detailOf(key).kind !== "command" && "break-words",
                  )}
                >
                  <span className="min-w-0 flex-1 basis-32">
                    <Value of={key} value={details[key]} />
                  </span>
                  {extra(key)}
                </dd>
              </div>
            ))}
          </dl>
          {foot(group)}
        </Panel>
      ))}
    </div>
  );
  return (
    <div ref={box} className="@container">
      <div className="grid items-start gap-cards @min-[40rem]:grid-cols-2">
        {column(LEFT)}
        {column(RIGHT)}
      </div>
    </div>
  );
}
