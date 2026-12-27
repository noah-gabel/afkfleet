// How many accounts a Member may link (D6-23): 10, unless an admin has raised it for them. Whoever is at
// their limit reads that before anything else when they add a bot, so nobody signs in at Microsoft for
// nothing, and so does whoever has started as many sign-ins there as a day has (D6-31). The fleet's Owner and its Admins raise it on the person's row under Admin.
import { useId, useRef, useState } from "react";
import { INPUT } from "../d3/shared/fields";
import { Sheet } from "../shared/Sheet";
import { StepHead } from "../shared/StepHead";
import { useShell } from "../shared/shell";
import { Button, cx } from "../shared/ui";
import { FLEET_LIMIT, MOST_ACCOUNTS, ownAccounts, TRIES_A_DAY } from "../shared/world/setup";
import type { Person } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { approversLine } from "./Linking";

/** In the place of "Add a bot" for whoever can't add one: no code of Microsoft's is asked for. */
export function AtLimit({ onClose, onGoOn }: { onClose: () => void; onGoOn: () => void }) {
  const { world } = useWorld();
  const { openPlace } = useShell();
  const limit = world.setup?.limit ?? FLEET_LIMIT;
  const linked = ownAccounts(world);
  // An admin may raise it while this is open.
  const hasRoom = linked < limit;
  return (
    <Sheet
      name="at-limit"
      title="Add a bot"
      onClose={onClose}
      footer={
        <>
          <Button data-name="limit-close" variant="outline" onClick={onClose}>
            Close
          </Button>
          {hasRoom ? (
            <Button data-name="limit-go-on" className="flex-1" onClick={onGoOn}>
              Add a bot
            </Button>
          ) : (
            <Button
              data-name="open-accounts"
              className="flex-1"
              onClick={() => {
                onClose();
                openPlace("accounts");
              }}
            >
              Open Accounts
            </Button>
          )}
        </>
      }
    >
      <StepHead
        key={hasRoom ? "room" : "full"}
        title={`You have ${linked} of ${limit} accounts`}
        line={
          hasRoom
            ? "Your limit was raised, so you can add another bot now."
            : `Every bot plays on an account of its own. Ask ${approversLine(world)} to raise your limit, or remove an account you don't need under Accounts.`
        }
      />
    </Sheet>
  );
}

/** The same for whoever has no try left at Microsoft today (D6-31): there's no code to be had. */
export const NO_TRIES = "No more tries today. Tomorrow you can add another.";
export function NoTries({ onClose }: { onClose: () => void }) {
  return (
    <Sheet
      name="no-tries"
      title="Add a bot"
      onClose={onClose}
      footer={
        <Button data-name="limit-close" variant="outline" className="flex-1" onClick={onClose}>
          Close
        </Button>
      }
    >
      <StepHead
        title={NO_TRIES}
        line={`Every code from Microsoft is a try, used or not. There are ${TRIES_A_DAY} a day.`}
      />
    </Sheet>
  );
}

/** On a Member's row under Admin: how many they have, and the way to let them have more. */
export function PersonLimit({ person }: { person: Person }) {
  const { world, act } = useWorld();
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const known = world.setup?.others[person.name];
  if (person.role !== "Member" || known === undefined) {
    return null;
  }
  const { accounts, limit } = known;
  const isRaised = limit > FLEET_LIMIT;
  const close = () => {
    setOpen(false);
    button.current?.focus({ preventScroll: true });
  };
  return (
    <div data-name="person-limit" className="flex w-full flex-wrap items-center gap-x-3 gap-y-2">
      <span
        data-name="limit-now"
        className={cx("flex-1", accounts >= limit ? "font-semibold" : "text-muted-foreground")}
      >
        {accounts} of {limit} accounts
      </span>
      <Button
        ref={button}
        data-name="raise-limit"
        variant="outline"
        size="sm"
        aria-label={`${isRaised ? "Change" : "Raise"} ${person.name}'s limit`}
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        {isRaised ? "Change the limit" : "Raise the limit"}
      </Button>
      {open ? (
        <Raise
          name={person.name}
          limit={limit}
          onNo={close}
          onYes={(to) => {
            act({ type: "setup", step: { do: "raise-limit", who: person.name, to } });
            close();
          }}
        />
      ) : null}
    </div>
  );
}

/** What it's raised to, and what that means: said and answered right there, as every question is (D2-7). */
function Raise({
  name,
  limit,
  onYes,
  onNo,
}: {
  name: string;
  limit: number;
  onYes: (to: number) => void;
  onNo: () => void;
}) {
  const id = useId();
  const [typed, setTyped] = useState(String(Math.min(MOST_ACCOUNTS, limit + 10)));
  // Never below what the fleet gives everybody; back to that is allowed once it was raised.
  const least = limit > FLEET_LIMIT ? FLEET_LIMIT : FLEET_LIMIT + 1;
  const to = /^\d{1,3}$/.test(typed.trim()) ? Number(typed) : Number.NaN;
  const isRight = to >= least && to <= MOST_ACCOUNTS;
  const take = () => {
    if (isRight) {
      onYes(to);
    }
  };
  return (
    <form
      data-name="raise-limit-confirm"
      className="flex w-full flex-wrap items-center gap-x-3 gap-y-2 surface-quiet p-3"
      onSubmit={(event) => {
        event.preventDefault();
        take();
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          event.stopPropagation();
          onNo();
        }
      }}
    >
      <div className="flex min-w-0 flex-1 basis-56 flex-col gap-1">
        <label htmlFor={id} className="flex flex-wrap items-center gap-2">
          {name} may link up to
          <input
            id={id}
            type="text"
            inputMode="numeric"
            autoComplete="off"
            data-name="limit-field"
            aria-describedby={`${id}-hint`}
            aria-invalid={!isRight}
            value={typed}
            onChange={(event) => setTyped(event.target.value)}
            className={cx(INPUT, "w-16 text-right font-mono")}
          />
          accounts
        </label>
        <p
          id={`${id}-hint`}
          aria-live="polite"
          className={cx(
            "text-note",
            isRight ? "text-muted-foreground" : "tone-destructive tone-word",
          )}
        >
          {isRight
            ? `The fleet gives every Member ${FLEET_LIMIT}. Each account still needs an admin's approval.`
            : `A whole number from ${least} to ${MOST_ACCOUNTS}.`}
        </p>
      </div>
      <div className="flex flex-wrap gap-2">
        <Button data-name="confirm-yes" size="sm" disabled={!isRight} onClick={take}>
          {limit > FLEET_LIMIT ? "Change it" : "Raise it"}
        </Button>
        <Button data-name="confirm-no" variant="outline" size="sm" onClick={onNo}>
          Cancel
        </Button>
      </div>
    </form>
  );
}
