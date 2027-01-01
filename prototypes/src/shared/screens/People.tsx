// Admin → People: the accounts that wait for approval, everybody in the fleet, each with a sheet of their own
// (D5-16), and the open invites.
import { ChevronRightIcon } from "lucide-react";
import { useState } from "react";
import { useAppWindow } from "../../frame/window";
import { useActivity } from "../activity";
import { plural, span } from "../format";
import { Badge, Button, EditionMark, Rows } from "../ui";
import { holdingsOf } from "../world/people";
import type { Person, World } from "../world/types";
import { useWorld } from "../world/world";
import { Block } from "./Block";
import { PersonSheet } from "./PersonSheet";

/** When `person` was here last, in a few words. */
export function seenWords({ seenAt, isOff }: Person, clock: number): string {
  if (isOff === true) {
    return "Can't sign in";
  }
  if (seenAt === null) {
    return "That's you";
  }
  const ago = clock - seenAt;
  return ago < 60 ? "Here now" : `Seen ${span(ago)} ago`;
}

/** What `person` has, in one line. */
function hasWords(world: World, person: Person): string {
  const { owns, waiting, uses } = holdingsOf(world, person);
  const words = [
    owns.length === 0 ? null : plural(owns.length, "bot"),
    uses.length === 0 ? null : `may use ${plural(uses.length, "bot")} of others`,
    waiting.length === 0 ? null : `${waiting.length} waiting for approval`,
  ].filter((one) => one !== null);
  return words.length === 0 ? "No bot yet" : words.join(", ");
}

export function People() {
  const { world } = useWorld();
  const { Invites } = useActivity().setup;
  const [open, setOpen] = useState<string | null>(null);
  const person = world.people.find(({ name }) => name === open);
  return (
    <>
      {world.approvals.length === 0 ? null : <Approvals />}
      <Block name="users" title="In the fleet">
        <Rows>
          {world.people.map((one) => (
            <li data-name="user-row" key={one.name} data-key={one.name}>
              <button
                type="button"
                data-name="open-person"
                aria-label={`Open ${one.name}`}
                onClick={() => setOpen(one.name)}
                className="flex w-full items-center gap-3 p-3 text-left -outline-offset-2 hover:bg-accent"
              >
                <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                  <span className="flex items-center gap-2">
                    <span className="font-semibold">{one.name}</span>
                    <Badge strong={one.role !== "Member"}>{one.role}</Badge>
                  </span>
                  <span className="text-note text-muted-foreground">{hasWords(world, one)}</span>
                </span>
                <span className="text-note text-muted-foreground">
                  {seenWords(one, world.clock)}
                </span>
                <ChevronRightIcon aria-hidden className="size-4 text-muted-foreground" />
              </button>
            </li>
          ))}
        </Rows>
      </Block>
      <Invites />
      {person === undefined ? null : <PersonSheet person={person} onClose={() => setOpen(null)} />}
    </>
  );
}

/** The accounts somebody linked that need an admin's word. */
function Approvals() {
  const { world, act } = useWorld();
  const { note } = useAppWindow();
  return (
    <Block name="approvals" title="Waiting for approval">
      <Rows>
        {world.approvals.map(({ name, by, edition, at }) => (
          <li
            data-name="approval-row"
            key={name}
            data-key={name}
            className="flex flex-wrap items-center gap-x-3 gap-y-2 p-3"
          >
            <span className="flex min-w-0 flex-1 basis-56 flex-wrap items-center gap-2">
              <span>
                <span className="font-semibold">{by}</span> linked{" "}
                <span className="font-mono font-semibold">{name}</span>
              </span>
              <EditionMark edition={edition} />
              <span className="text-note text-muted-foreground">{span(world.clock - at)} ago</span>
            </span>
            <span className="flex gap-1.5">
              <Button
                size="sm"
                aria-label={`Approve ${name}`}
                onClick={() => {
                  act({ type: "approve", account: name });
                  note(`Approved. ${name} starts by itself if ${by} has set it up.`);
                }}
              >
                Approve
              </Button>
              <Button
                variant="outline"
                size="sm"
                aria-label={`Decline ${name}`}
                onClick={() => {
                  act({ type: "decline", account: name });
                  note(`Declined. ${name} isn't linked any more.`);
                }}
              >
                Decline
              </Button>
            </span>
          </li>
        ))}
      </Rows>
    </Block>
  );
}
