// The Workshop's example of how a script reaches a friend: what its author declares on the left, and what
// the app makes of it on the right. It only shows; there's no editor here.
import type { ReactNode } from "react";
import { Panel } from "../../shared/ui";

export interface Declaration {
  name: string;
  about: string;
  /** Another thing it says about itself, such as a line's sentence. */
  more?: { label: string; value: string };
  settings: readonly { label: string; kind: string; starts: string }[];
  /** Option A: the background tasks and quick actions that go with it. */
  offers?: { tasks: readonly string[]; actions: readonly string[] };
  counters: readonly string[];
}

export function Declared({
  declaration,
  children,
}: {
  declaration: Declaration;
  /** What a friend sees. */
  children: ReactNode;
}) {
  const { name, about, more, settings, offers, counters } = declaration;
  return (
    <div className="@container/example">
      <div className="grid items-start gap-3 @min-[40rem]/example:grid-cols-2">
        <Panel name="script-declares" title="What the script declares">
          <dl className="flex flex-col gap-2.5">
            <Row label="Name" value={name} />
            <Row label="Line" value={about} />
            {more === undefined ? null : <Row label={more.label} value={more.value} />}
            <div>
              <dt className="text-note text-muted-foreground">Settings</dt>
              <dd>
                <ul className="mt-1 rule-y surface-nest">
                  {settings.map((one) => (
                    <li
                      key={one.label}
                      className="flex flex-wrap items-baseline gap-x-3 px-2.5 py-1.5"
                    >
                      <span className="flex-1 font-semibold">{one.label}</span>
                      <span className="text-muted-foreground">{one.kind}</span>
                      <span className="font-mono text-xs">{one.starts}</span>
                    </li>
                  ))}
                </ul>
              </dd>
            </div>
            {offers === undefined ? null : (
              <>
                <Row label="Background tasks" value={offers.tasks.join(", ") || "none"} />
                <Row label="Quick actions" value={offers.actions.join(", ") || "none"} />
              </>
            )}
            <Row label="Counts" value={counters.join(", ")} />
          </dl>
        </Panel>
        <Panel name="friend-sees" title="This is what a friend sees">
          <div inert className="flex flex-col gap-3">
            {children}
          </div>
        </Panel>
      </div>
    </div>
  );
}

function Row({ label, value }: { label: string; value: string }) {
  return (
    <div>
      <dt className="text-note text-muted-foreground">{label}</dt>
      <dd>{value}</dd>
    </div>
  );
}
