// One entry of the audit log, in a window: when exactly, who from where, how it ended, and what was there before.
import { useEventWords } from "../shared/bot/wording";
import { Sheet } from "../shared/Sheet";
import { useShell } from "../shared/shell";
import { Button, StatusLine } from "../shared/ui";
import { dayName } from "../shared/world/events";
import type { FleetEvent } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { setNow } from "./now";

/** Made up: where each of them was. */
const FROM: Readonly<Record<string, string>> = {
  alex: "192.0.2.10",
  sam: "192.0.2.24",
  kim: "198.51.100.7",
  robin: "203.0.113.51",
  mia: "203.0.113.90",
};

export const ENDED = {
  failed: { word: "Didn't work", tone: "warning" },
  denied: { word: "Refused", tone: "destructive" },
} as const;

/** What the sentence says in passing, as what was there before and what came. */
function changeIn(phrase: string): readonly (readonly [string, string])[] {
  const job = /^changed .+'s job from (.+) to (.+)$/.exec(phrase);
  const role = /^made (\w+) an? (Admin|Member)$/.exec(phrase);
  const moved = /^moved \S+ from (.+) to (.+)$/.exec(phrase);
  const [, before, after] = job ?? moved ?? [];
  return before !== undefined && after !== undefined
    ? [
        ["Before", before],
        ["After", after],
      ]
    : role !== null
      ? [
          ["Before", role[2] === "Admin" ? "Member" : "Admin"],
          ["After", role[2] ?? ""],
        ]
      : [];
}

export function AuditEntry({ event, onClose }: { event: FleetEvent; onClose: () => void }) {
  const { world } = useWorld();
  const { openBot } = useShell();
  const phrase = useEventWords()(event);
  const { subject, who, bot, day, time, ended } = event;
  const role = world.people.find(({ name }) => name === who)?.role;
  const rows: readonly (readonly [string, string])[] = [
    [
      "When",
      `${dayName(day, world.clock)}, ${time}:${String((event.id * 17) % 60).padStart(2, "0")}`,
    ],
    ...(who === null
      ? []
      : [
          ["Who", role === undefined ? who : `${who}, ${role}`] as const,
          ["From", FROM[who] ?? "192.0.2.10"] as const,
        ]),
    ...changeIn(phrase),
  ];
  const isThere = world.bots.some(({ name }) => name === bot);
  return (
    <Sheet
      name="audit-entry"
      title="What happened"
      onClose={onClose}
      footer={
        who === null && !isThere ? null : (
          <>
            {who === null ? null : (
              <Button
                data-name="only-them"
                variant="outline"
                className="flex-1"
                onClick={() => {
                  setNow({ auditOf: { who } });
                  onClose();
                }}
              >
                Only what {who} did
              </Button>
            )}
            {bot === null || !isThere ? null : (
              <Button
                data-name="entry-bot"
                variant="outline"
                className="flex-1"
                onClick={() => openBot(bot)}
              >
                Open {bot}
              </Button>
            )}
          </>
        )
      }
    >
      <p className="text-pretty type-section">
        {subject} {phrase}
      </p>
      {ended === undefined ? null : (
        <StatusLine tone={ENDED[ended].tone}>{ENDED[ended].word}</StatusLine>
      )}
      <dl className="grid grid-cols-[auto_1fr] gap-x-6 gap-y-1.5">
        {rows.map(([what, is]) => (
          <div key={what} className="contents">
            <dt className="text-muted-foreground">{what}</dt>
            <dd className="select-text">{is}</dd>
          </div>
        ))}
      </dl>
    </Sheet>
  );
}
