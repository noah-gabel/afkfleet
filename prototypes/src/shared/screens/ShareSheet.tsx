// Sharing a bot: with whom, and what they may do with it. Before it's done it says what that means for the chat:
// whoever sees the bot reads all of it, payments and private messages too (D5-11, D5-12).
import { useState } from "react";
import { Field, INPUT } from "../../d3/shared/fields";
import { useAppWindow } from "../../frame/window";
import { Sheet } from "../Sheet";
import { Button, ChoiceCard, cx, Rows, Select } from "../ui";
import { MAY } from "../world/people";
import type { Account, Right } from "../world/types";
import { useWorld } from "../world/world";
import { Block } from "./Block";

const RIGHTS: readonly { value: Right; title: string; about: string }[] = [
  { value: "view", title: "See it", about: "How it's doing, what it carries, and its chat." },
  {
    value: "control",
    title: "Control it",
    about: "Also start and stop it, sell now, and write in its chat.",
  },
  {
    value: "manage",
    title: "Manage it",
    about:
      "Also change its job, pay its money out, see where it stands, play as it, and share it on.",
  },
];

export function ShareSheet({ account, onClose }: { account: Account; onClose: () => void }) {
  const { world, act } = useWorld();
  const { note } = useAppWindow();
  const { name, sharedWith } = account;
  const [typed, setTyped] = useState("");
  const [may, setMay] = useState<Right>("view");
  const start = typed.trim().toLowerCase();
  const others = world.people.filter(
    (one) => one.name !== world.me && !sharedWith.some(({ who }) => who === one.name),
  );
  const like = start === "" ? [] : others.filter((one) => one.name.startsWith(start));
  const who = like.find((one) => one.name === start)?.name ?? null;
  const has = sharedWith.find((one) => one.who === start);
  const share = () => {
    if (who !== null) {
      act({ type: "people", step: { do: "share", account: name, who, may } });
      note(`${who} may ${MAY[may]} now.`);
      setTyped("");
    }
  };
  return (
    <Sheet
      name="share-sheet"
      title={`Share ${name}`}
      onClose={onClose}
      footer={
        <>
          <Button data-name="share-it" className="flex-1" disabled={who === null} onClick={share}>
            {who === null ? "Share it" : `Share it with ${who}`}
          </Button>
          <Button variant="outline" onClick={onClose}>
            Close
          </Button>
        </>
      }
    >
      <Field
        name="share-with"
        label="With whom?"
        hint={
          like.length > 0 && who === null
            ? undefined
            : "Their name in this fleet. Whoever isn't here yet needs an invitation first."
        }
        problem={
          has !== undefined
            ? `${has.who} may ${MAY[has.may]} already. Change it below.`
            : start !== "" && like.length === 0
              ? "Nobody in this fleet has such a name."
              : null
        }
      >
        {({ id, describedBy, invalid }) => (
          <>
            <input
              id={id}
              aria-describedby={describedBy}
              aria-invalid={invalid}
              autoComplete="off"
              spellCheck={false}
              placeholder="Type the start of their name"
              value={typed}
              onChange={({ currentTarget }) => setTyped(currentTarget.value)}
              className={INPUT}
            />
            {like.length === 0 || who !== null ? null : (
              <span data-name="share-names" className="flex flex-wrap gap-1.5">
                {like.map((one) => (
                  <Button
                    key={one.name}
                    variant="outline"
                    size="sm"
                    onClick={() => setTyped(one.name)}
                  >
                    {one.name}
                  </Button>
                ))}
              </span>
            )}
          </>
        )}
      </Field>
      <fieldset className="flex flex-col gap-2">
        <legend className="mb-1 text-note font-semibold">What may they do?</legend>
        {RIGHTS.map(({ value, title, about }) => (
          <ChoiceCard
            key={value}
            title={title}
            about={about}
            chosen={may === value}
            onChoose={() => setMay(value)}
          />
        ))}
      </fieldset>
      <p data-name="reads-the-chat" className="text-muted-foreground">
        Whoever sees {name} reads its whole chat, with payments and private messages.
      </p>
      {sharedWith.length === 0 ? null : (
        <Block name="shared-with" title="Who may use it now">
          <Rows>
            {sharedWith.map((one) => (
              <li
                key={one.who}
                data-key={one.who}
                data-name="grant-row"
                className={cx("flex flex-wrap items-center gap-x-3 gap-y-2 p-3")}
              >
                <span className="min-w-0 flex-1 font-semibold">{one.who}</span>
                <Select
                  label={`What ${one.who} may do`}
                  hideLabel
                  value={one.may}
                  onChange={({ currentTarget }) => {
                    const next = RIGHTS.find(({ value }) => value === currentTarget.value);
                    if (next !== undefined) {
                      act({
                        type: "people",
                        step: { do: "share", account: name, who: one.who, may: next.value },
                      });
                    }
                  }}
                >
                  {RIGHTS.map(({ value }) => (
                    <option key={value} value={value}>
                      May {MAY[value]}
                    </option>
                  ))}
                </Select>
                <Button
                  data-name="unshare"
                  variant="outline"
                  size="sm"
                  aria-label={`Stop sharing with ${one.who}`}
                  onClick={() =>
                    act({ type: "people", step: { do: "unshare", account: name, who: one.who } })
                  }
                >
                  Stop sharing
                </Button>
              </li>
            ))}
          </Rows>
        </Block>
      )}
    </Sheet>
  );
}
