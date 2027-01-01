// A server by its address: a new one for the fleet's list, or another address for one that's there.
import { useState } from "react";
import { TextField } from "../d10/fields";
import { useAppWindow } from "../frame/window";
import { Sheet } from "../shared/Sheet";
import { Button } from "../shared/ui";
import { SERVERS } from "../shared/world/jobs";
import { readNow, setNow, useNow } from "./now";
import { entriesOf, MOST_SERVERS, wrongEntry } from "./servers";

export function AddressSheet({
  was = null,
  onClose,
  onDone = onClose,
}: {
  /** The one whose address changes; null for a new one. */
  was?: string | null;
  onClose: () => void;
  onDone?: () => void;
}) {
  const { note } = useAppWindow();
  const now = useNow();
  const [typed, setTyped] = useState(was ?? "");
  const address = typed.trim().toLowerCase();
  const isKnown =
    address !== was &&
    (entriesOf(now).some((one) => one.address === address) ||
      SERVERS.some((one) => one.address === address));
  const isFull = was === null && entriesOf(now).length >= MOST_SERVERS;
  const problem =
    address === "" ? null : isKnown ? "It's on the list already." : wrongEntry(address);
  const done = () => {
    const entry = { name: address, address };
    const { servers, kicks } = readNow();
    setNow(
      was === null
        ? { servers: [...servers, entry] }
        : {
            servers: servers.map((one) => (one.name === was ? entry : one)),
            kicks: { ...kicks, [address]: kicks[was] ?? [] },
          },
    );
    note(was === null ? `${address} is on the list.` : `It's ${address} now.`);
    onDone();
  };
  return (
    <Sheet
      name="address-sheet"
      title={was === null ? "Add a server" : "Change its address"}
      onClose={onClose}
      footer={
        <>
          <Button variant="outline" onClick={onClose}>
            Cancel
          </Button>
          <Button
            data-name="save-address"
            className="flex-1"
            disabled={address === "" || problem !== null || address === was || isFull}
            onClick={done}
          >
            {was === null ? "Add it" : "Change it"}
          </Button>
        </>
      }
    >
      <p className="text-muted-foreground">
        {was === null
          ? "Then everybody can pick it for a bot, and you can set how afkfleet reads it. Nobody has to: a bot can play on any server by its address."
          : "What's set for it stays. Bots that play there stay where they are."}
      </p>
      <TextField
        name="server-address"
        label="Its address"
        mono
        isFirst
        most={259}
        placeholder="play.example.com"
        value={typed}
        problem={
          isFull ? `${MOST_SERVERS} are on the list, more don't fit. Remove one first.` : problem
        }
        onChange={setTyped}
      />
    </Sheet>
  );
}
