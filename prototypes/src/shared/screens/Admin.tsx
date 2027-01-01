// Admin, one area with a navigation of its own: People, Machines and the Audit log.
import { Dense } from "../Dense";
import { type AdminPart, useShell } from "../shell";
import { CountBadge, ScreenTitle } from "../ui";
import { isAudited } from "../world/events";
import { useWorld } from "../world/world";
import { FilteredEvents } from "./EventTimeline";
import { MachinePage, Machines } from "./Machines";
import { People } from "./People";

const PARTS: readonly { part: AdminPart; name: string }[] = [
  { part: "people", name: "People" },
  { part: "machines", name: "Machines" },
  { part: "audit", name: "Audit log" },
];

export function Admin({
  part,
  machine,
}: {
  part: AdminPart;
  /** The machine whose page is open. */
  machine: string | null;
}) {
  const { world } = useWorld();
  const { openPlace } = useShell();
  if (machine !== null) {
    return <MachinePage name={machine} />;
  }
  return (
    <div data-name="admin" className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center gap-x-4 gap-y-2 border-b">
        <ScreenTitle className="pb-2">Admin</ScreenTitle>
        <nav aria-label="Admin" className="flex gap-1">
          {PARTS.map((one) => (
            <button
              key={one.part}
              type="button"
              data-name={`admin-${one.part}`}
              aria-current={one.part === part ? "page" : undefined}
              onClick={() => openPlace("admin", one.part)}
              className="-mb-px inline-flex h-9 items-center gap-1.5 border-b-2 border-transparent px-2.5 text-muted-foreground -outline-offset-2 hover:text-foreground aria-[current=page]:border-primary aria-[current=page]:font-semibold aria-[current=page]:text-foreground"
            >
              {one.name}
              {one.part === "people" ? (
                <CountBadge count={world.approvals.length} what="waiting for approval" />
              ) : null}
            </button>
          ))}
        </nav>
      </div>
      {/* Read as tables: compact in any window. */}
      <Dense key={part} className="flex flex-col gap-cards">
        {part === "people" ? (
          <People />
        ) : part === "machines" ? (
          <Machines />
        ) : (
          <FilteredEvents isShown={isAudited} />
        )}
      </Dense>
    </div>
  );
}
