// The invites that are over: who came with them, and which ended without anybody.
import { Sheet } from "../shared/Sheet";
import { Empty, Rows } from "../shared/ui";
import { useWorld } from "../shared/world/world";
import { type PastInvite, useNow } from "./now";

/** Made up, like everybody in this fleet. */
const PAST: readonly PastInvite[] = [
  { role: "Member", by: "alex", how: "robin joined with it on 23 December" },
  { role: "Member", by: "sam", how: "mia joined with it on 22 December" },
  { role: "Member", by: "alex", how: "Taken back on 20 December" },
  { role: "Admin", by: "alex", how: "Nobody used it, it ended on 20 December" },
  { role: "Member", by: "sam", how: "kim joined with it on 18 December" },
  { role: "Member", by: "alex", how: "sam joined with it on 18 December" },
];

export function EarlierInvites({ onClose }: { onClose: () => void }) {
  const { world } = useWorld();
  const { takenBack } = useNow();
  const all = [...takenBack, ...(world.people.length === 1 ? [] : PAST)];
  return (
    <Sheet name="earlier-invites" title="Earlier invites" onClose={onClose}>
      {all.length === 0 ? (
        <Empty title="None yet">An invite stands here once somebody used it, or it ended.</Empty>
      ) : (
        <Rows>
          {all.map(({ role, by, how }, at) => (
            <li
              // biome-ignore lint/suspicious/noArrayIndexKey: they never change places
              key={at}
              data-name="earlier-invite"
              className="flex flex-col gap-0.5 p-3"
            >
              <span>{how}</span>
              <span className="text-note text-muted-foreground">
                For a new {role}, by {by}
              </span>
            </li>
          ))}
        </Rows>
      )}
    </Sheet>
  );
}
