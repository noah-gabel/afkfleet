// "Who may use whose bots", for an admin: everything that's shared in the fleet in one list, with the way to end it.
// What a role gives by itself isn't in it: that's said where the role stands.
import { useState } from "react";
import { Confirm } from "../d9/Confirm";
import { BotTile } from "../shared/icons";
import { Sheet } from "../shared/Sheet";
import { Button, Empty, Rows, Select } from "../shared/ui";
import { MAY } from "../shared/world/people";
import type { Grant, World } from "../shared/world/types";
import { useWorld } from "../shared/world/world";

interface Shared extends Grant {
  bot: string;
  owner: string;
}

export const sharedIn = ({ accounts, me }: World): readonly Shared[] =>
  accounts.flatMap(({ name, sharedBy, sharedWith }) =>
    sharedWith.map((grant) => ({ ...grant, bot: name, owner: sharedBy ?? me })),
  );

const ANY = "";

export function SharedSheet({ onClose }: { onClose: () => void }) {
  const { world, act } = useWorld();
  const [who, setWho] = useState(ANY);
  const [asked, setAsked] = useState<string | null>(null);
  const all = sharedIn(world);
  const names = [...new Set(all.flatMap((one) => [one.owner, one.who]))].toSorted();
  const shown = all.filter((one) => who === ANY || one.owner === who || one.who === who);
  const roleOf = (name: string) => world.people.find((one) => one.name === name)?.role;
  return (
    <Sheet name="shared-sheet" title="Who may use whose bots" wide onClose={onClose}>
      {all.length === 0 ? (
        <Empty title="Nothing is shared">
          Here stands every bot somebody lets somebody else use. Admins can use every Member's bot
          without that.
        </Empty>
      ) : (
        <>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <p className="text-muted-foreground">Admins can use every Member's bot without that.</p>
            {names.length < 3 ? null : (
              <Select
                label="Person"
                value={who}
                onChange={({ currentTarget }) => setWho(currentTarget.value)}
              >
                <option value={ANY}>Everyone</option>
                {names.map((name) => (
                  <option key={name}>{name}</option>
                ))}
              </Select>
            )}
          </div>
          <Rows>
            {shown.map(({ bot, owner, who: whom, may, by = owner, on }) => {
              const key = `${bot} ${whom}`;
              const needsNone = roleOf(whom) !== "Member" && roleOf(owner) === "Member";
              return (
                <li
                  key={key}
                  data-key={key}
                  data-name="shared-row"
                  className="flex flex-wrap items-center gap-3 p-3"
                >
                  <BotTile
                    name={bot}
                    colour={world.accounts.find((one) => one.name === bot)?.tile ?? 1}
                  />
                  <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                    <span>
                      <span className="font-semibold">{whom}</span> may{" "}
                      {MAY[may].replace(" it", "")}{" "}
                      <span className="font-mono font-semibold">{bot}</span>
                    </span>
                    <span className="text-note text-muted-foreground">
                      {needsNone
                        ? `${owner}'s bot. ${whom} is an admin and may without this`
                        : `${owner}'s bot. Shared by ${by}${on === undefined ? "" : ` on ${on}`}`}
                    </span>
                  </span>
                  <Button
                    data-name="end-shared"
                    variant="outline"
                    size="sm"
                    aria-label={`Stop sharing ${bot} with ${whom}`}
                    onClick={() => setAsked(asked === key ? null : key)}
                  >
                    Stop
                  </Button>
                  {asked === key ? (
                    <Confirm
                      name="end-shared-confirm"
                      yes="Stop sharing"
                      onNo={() => setAsked(null)}
                      onYes={() => {
                        act({ type: "people", step: { do: "unshare", account: bot, who: whom } });
                        setAsked(null);
                      }}
                    >
                      {whom} loses {bot} at once, also in the middle of a game. {owner} can share it
                      again.
                    </Confirm>
                  ) : null}
                </li>
              );
            })}
          </Rows>
        </>
      )}
    </Sheet>
  );
}
