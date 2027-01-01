// Admin → People: the accounts that wait for approval, everybody in the fleet, each with a sheet of their own
// (D5-16), and the open invites. A list says who somebody is and how they're doing; the rest is in their window.
import { ChevronRightIcon, UsersRoundIcon } from "lucide-react";
import { useState } from "react";
import { Confirm } from "../../d9/Confirm";
import { useAppWindow } from "../../frame/window";
import { setNow, useNow } from "../../today/now";
import { SharedSheet } from "../../today/Shared";
import { useActivity } from "../activity";
import { plural, span } from "../format";
import { Badge, Button, EditionMark, Rows } from "../ui";
import { holdingsOf } from "../world/people";
import type { Person } from "../world/types";
import { useWorld } from "../world/world";
import { Block } from "./Block";
import { PersonSheet } from "./PersonSheet";

/** When `person` was here last, in a few words. */
export function seenWords({ seenAt, isOff, hasNoCodes }: Person, clock: number): string {
  if (isOff === true) {
    return "Can't sign in";
  }
  if (seenAt === null) {
    return "That's you";
  }
  if (hasNoCodes === true) {
    return "Hasn't finished signing up";
  }
  const ago = clock - seenAt;
  return ago < 60 ? "Here now" : `Seen ${span(ago)} ago`;
}

export function People() {
  const { world } = useWorld();
  const { Invites } = useActivity().setup;
  const [open, setOpen] = useState<string | null>(null);
  const [isShared, setShared] = useState(false);
  const person = world.people.find(({ name }) => name === open);
  return (
    <>
      {world.approvals.length === 0 ? null : <Approvals />}
      <Block
        name="users"
        title="In the fleet"
        aside={
          world.people.length === 1 ? null : (
            <Button
              data-name="open-shared"
              variant="outline"
              size="sm"
              onClick={() => setShared(true)}
            >
              <UsersRoundIcon aria-hidden />
              Who may use whose bots
            </Button>
          )
        }
      >
        <Rows>
          {world.people.map((one) => {
            const many = holdingsOf(world, one).owns.length;
            return (
              <li data-name="user-row" key={one.name} data-key={one.name}>
                <button
                  type="button"
                  data-name="open-person"
                  aria-label={`Open ${one.name}`}
                  onClick={() => setOpen(one.name)}
                  className="flex min-h-12 w-full items-center gap-3 px-3 py-2 text-left -outline-offset-2 hover:bg-accent"
                >
                  <span className="flex min-w-0 flex-1 items-center gap-2">
                    <span className="truncate font-semibold">{one.name}</span>
                    <Badge strong={one.role !== "Member"}>{one.role}</Badge>
                  </span>
                  <span className="shrink-0 text-note text-muted-foreground">
                    {many === 0 ? "No bot yet" : plural(many, "bot")}
                  </span>
                  <span className="w-42 shrink-0 text-right text-note text-muted-foreground">
                    {seenWords(one, world.clock)}
                  </span>
                  <ChevronRightIcon aria-hidden className="size-4 shrink-0 text-muted-foreground" />
                </button>
              </li>
            );
          })}
        </Rows>
      </Block>
      <Invites />
      {person === undefined ? null : <PersonSheet person={person} onClose={() => setOpen(null)} />}
      {isShared ? <SharedSheet onClose={() => setShared(false)} /> : null}
    </>
  );
}

/** The accounts somebody linked that need an admin's word. */
function Approvals() {
  const { world, act } = useWorld();
  const { note } = useAppWindow();
  const { isDecided } = useNow();
  const [declines, setDeclines] = useState<string | null>(null);
  /** Another admin was faster, or its owner took it back: it goes from the list, and a line says why. */
  const isLate = (name: string, by: string): boolean => {
    if (isDecided) {
      setNow({ isDecided: false });
      act({ type: "decline", account: name });
      note(`${name} isn't waiting any more: ${by} took it back, or somebody else decided.`);
    }
    return isDecided;
  };
  return (
    <Block name="approvals" title="Waiting for approval">
      <Rows>
        {world.approvals.map(({ name, by, edition, at }) => {
          return (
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
                <span className="text-note text-muted-foreground">
                  {span(world.clock - at)} ago
                </span>
              </span>
              <span className="flex gap-1.5">
                <Button
                  size="sm"
                  aria-label={`Approve ${name}`}
                  onClick={() => {
                    if (!isLate(name, by)) {
                      act({ type: "approve", account: name });
                      note(`Approved. ${name} starts by itself if ${by} has set it up.`);
                    }
                  }}
                >
                  Approve
                </Button>
                <Button
                  data-name="decline"
                  variant="outline"
                  size="sm"
                  aria-label={`Decline ${name}`}
                  onClick={() => {
                    if (!isLate(name, by)) {
                      setDeclines(declines === name ? null : name);
                    }
                  }}
                >
                  Decline
                </Button>
              </span>
              {declines === name ? (
                <Confirm
                  name="decline-confirm"
                  yes="Decline it"
                  onNo={() => setDeclines(null)}
                  onYes={() => {
                    setDeclines(null);
                    act({ type: "decline", account: name });
                    note(`Declined. ${name} isn't linked any more.`);
                  }}
                >
                  {by}'s sign-in for {name} is deleted. {by} sees that an admin declined it, and can
                  link it again.
                </Confirm>
              ) : null}
            </li>
          );
        })}
      </Rows>
    </Block>
  );
}
