// A bot's background tasks in small: one more comes between the others, and goes again.
import { PlusIcon } from "lucide-react";
import { useRef } from "react";
import { Moves } from "../shared/motion/Moves";
import { useGround } from "../shared/motion/useGround";
import { Button, StatusLine } from "../shared/ui";
import type { StageProps } from "./stage";

const LINES = [
  { id: "payout", name: "Pay out", says: "has 270,30M of 300M" },
  { id: "eat", name: "Eat", says: "hunger 15, eats below 14" },
  { id: "stars", name: "Stars to spawners", says: "from 64 stars" },
];
const NEW = { id: "auction", name: "Auction", says: "lists 3 diamonds at 27K" };

export function ListStage({ there, onPress }: StageProps) {
  const card = useRef<HTMLDivElement>(null);
  useGround(card);
  const [first, ...rest] = LINES;
  const lines = first === undefined || !there ? LINES : [first, NEW, ...rest];
  return (
    <div className="flex h-full flex-col p-4">
      <div ref={card} className="relative surface-list">
        <Moves as="ul" className="rule-y">
          {lines.map(({ id, name, says }) => (
            <li
              key={id}
              data-key={id}
              className="flex h-[calc(var(--spacing)*9)] items-center justify-between gap-3 px-3"
            >
              <span className="min-w-0 truncate">
                <span className="font-semibold">{name}</span>{" "}
                <span className="text-note text-muted-foreground">{says}</span>
              </span>
              <StatusLine tone="success" bare>
                On
              </StatusLine>
            </li>
          ))}
        </Moves>
      </div>
      <span data-adds className="mt-auto inline-flex self-start">
        <Button variant="ghost" size="sm" onClick={onPress}>
          <PlusIcon aria-hidden />
          Add
        </Button>
      </span>
    </div>
  );
}
