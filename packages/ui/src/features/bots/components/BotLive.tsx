// A bot's live facts on its screen (Plan.md P18.7; ADR-0063; docs/ui-contract.md, "A bot's live
// facts"): its health, its hunger, what's in its hand, its 41 slots and, for a manager, where it
// stands. They're watched while the card is on screen, and change as the bot's agent says. A plain
// form of its own, until the design track gives it one.
//
// What isn't known is a quiet placeholder, never a number, never "Empty", never an error. A slot that
// stops being known (a container the bot opens hides its armor and its offhand) keeps showing what
// it last held, and after 10 seconds it's muted and says since when. While live updates are down the
// last values stay, under the frame's own line about it. When the watch itself ran out, its
// renewals refused, they stay too, and one line of the card's own says that this is the last known
// state, until a renewal is granted. That line is a status region, which a screen reader hears once; the
// values are none: it would read out every change.
import { useId } from "react";

import { HOTBAR, isFaded, isLastKnown } from "../../../api/liveFacts";
import { Facts } from "../../../components/Facts";
import { Card } from "../../../components/ui/card";
import type { BotResponse } from "../../../generated/BotResponse";
import type { FactsPart } from "../../../generated/FactsPart";
import { useNow } from "../../../hooks/useNow";
import { useLiveFacts } from "../hooks/useLiveFacts";
import { nextChange, type SlotRow, slotRows } from "../liveSlots";
import { botActions } from "../permissions";
import {
  heldLine,
  LIVE_AGENT_TOO_OLD,
  LIVE_DIMENSION,
  LIVE_EMPTY,
  LIVE_HEADING,
  LIVE_HEALTH,
  LIVE_HELD,
  LIVE_HUNGER,
  LIVE_INVENTORY,
  LIVE_LAST_KNOWN,
  LIVE_NOT_KNOWN,
  LIVE_NOTHING_COMES,
  LIVE_POSITION,
  notKnownSince,
  outOf,
  positionLine,
  slotsLabel,
} from "../texts";
import { ItemFields } from "./ItemFields";

/** What the card watches, and what it watches for a manager: the server refuses anyone else a place. */
const PARTS: readonly FactsPart[] = ["vitals", "inventory"];
const MANAGERS_PARTS: readonly FactsPart[] = ["vitals", "place", "inventory"];

/** The most hunger a bot can have, in half drumsticks. */
const FULL_FOOD = 20;

/** Stands where a value will: of a value's height, and for a screen reader a word. */
function Placeholder() {
  return (
    <span className="inline-flex h-[1lh] items-center align-top" data-slot="placeholder">
      <span className="h-[0.75em] w-16 rounded-sm bg-muted" aria-hidden />
      <span className="sr-only">{LIVE_NOT_KNOWN}</span>
    </span>
  );
}

/** One row of the inventory; `held` when its slot is the one in the bot's hand. */
function Row({ row, held, now }: { row: SlotRow; held: boolean; now: number }) {
  const { slot } = row;
  const faded = slot !== null && isFaded(slot, now);
  return (
    <li className="flex flex-col gap-0.5 border-t pt-2" data-faded={faded ? true : undefined}>
      <p className="font-mono text-xs text-muted-foreground">
        {slotsLabel(row.first, row.last, held)}
      </p>
      {slot === null ? (
        <p className="text-sm">
          <Placeholder />
        </p>
      ) : slot.last === null ? (
        <p className="text-sm text-muted-foreground">{LIVE_EMPTY}</p>
      ) : (
        <ItemFields item={slot.last.item} maxUses={slot.last.maxDurability} faded={faded} />
      )}
      {faded && slot.unknownSince !== null ? (
        <p className="text-xs text-muted-foreground">{notKnownSince(slot.unknownSince)}</p>
      ) : null}
    </li>
  );
}

/** `bot`'s Live card. */
export function BotLive({ bot }: { bot: BotResponse }) {
  const manages = botActions(bot.account.level).place;
  const known = useLiveFacts(bot.id, manages ? MANAGERS_PARTS : PARTS);
  const { status, vitals, place, held, slots } = known;
  const now = useNow((at) => nextChange(known, at));
  const headingId = useId();
  const slotsId = useId();
  // Only a watched bot's facts come: a status this version doesn't know says that none do, and so
  // does a server that knows no watch.
  const nothingComes =
    status === null || status === "watching"
      ? undefined
      : status === "agent_too_old"
        ? LIVE_AGENT_TOO_OLD
        : LIVE_NOTHING_COMES;
  const facts = [
    {
      term: LIVE_HEALTH,
      value: vitals?.health === undefined ? undefined : outOf(vitals.health, vitals.max_health),
    },
    {
      term: LIVE_HUNGER,
      value: vitals?.food === undefined ? undefined : outOf(vitals.food, FULL_FOOD),
    },
    { term: LIVE_HELD, value: held === null ? undefined : heldLine(held) },
    ...(manages
      ? [
          {
            term: LIVE_POSITION,
            value: place === null ? undefined : positionLine(place.x, place.y, place.z),
          },
          { term: LIVE_DIMENSION, value: place?.dimension },
        ]
      : []),
  ];
  return (
    <section aria-labelledby={headingId}>
      <Card className="gap-3 p-3">
        <div>
          <h2 id={headingId} className="text-base font-semibold">
            {LIVE_HEADING}
          </h2>
          <p role="status" className="text-sm text-muted-foreground">
            {isLastKnown(known, now) ? LIVE_LAST_KNOWN : null}
          </p>
        </div>
        {nothingComes === undefined ? (
          <>
            <Facts
              facts={facts.map(({ term, value }) => ({ term, value: value ?? <Placeholder /> }))}
              place="screen"
            />
            <div className="flex flex-col gap-1">
              <h3 id={slotsId} className="text-sm font-semibold">
                {LIVE_INVENTORY}
              </h3>
              <ol aria-labelledby={slotsId} className="flex flex-col gap-2">
                {slotRows(slots).map((row) => (
                  <Row
                    key={row.first}
                    row={row}
                    held={held !== null && row.first === HOTBAR + held && row.last === row.first}
                    now={now}
                  />
                ))}
              </ol>
            </div>
          </>
        ) : (
          <p className="text-sm">{nothingComes}</p>
        )}
      </Card>
    </section>
  );
}
