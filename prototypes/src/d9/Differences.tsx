// One value that's different, as it was and as it is, side by side where there's room.
import type { DetailKey } from "../shared/world/presets";
import { asTitle } from "../shared/world/servers";
import { Value } from "./Value";

interface Side {
  label: string;
  value: string;
}

export function Differences({ of, one, other }: { of: DetailKey; one: Side; other: Side }) {
  return (
    <div data-name="difference" className="flex flex-col gap-1">
      <h3 className="font-semibold">{asTitle(of)}</h3>
      <dl className="flex flex-wrap gap-x-6 gap-y-1.5">
        {[one, other].map(({ label, value }) => (
          <div key={label} className="min-w-0 flex-1 basis-44">
            <dt className="text-note text-muted-foreground">{label}</dt>
            <dd>
              <Value of={of} value={value} />
            </dd>
          </div>
        ))}
      </dl>
    </div>
  );
}
