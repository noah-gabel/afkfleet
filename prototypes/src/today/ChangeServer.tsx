// Another server for a bot that has one: what's picked here is said with what it costs, and the bot goes there at
// once. Only somebody with Manage gets here.
import { useState } from "react";
import { TextField } from "../d10/fields";
import { useAppWindow } from "../frame/window";
import { isOn } from "../shared/bot/state";
import { ServerMark } from "../shared/icons";
import { Sheet } from "../shared/Sheet";
import { Button, ChoiceCard } from "../shared/ui";
import { cannotJoin } from "../shared/world/bedrock";
import { SERVERS, serverNameOf } from "../shared/world/jobs";
import { KNOWN, knownAt, presetIdOf } from "../shared/world/madeUp";
import type { Bot, ServerId } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { useNow } from "./now";
import { entriesOf, wrongEntry } from "./servers";

interface Place {
  server: ServerId;
  name: string;
  /** What's typed for it, where the app doesn't know it by itself. */
  address?: string;
  line: string;
}

export function ChangeServer({ bot, onClose }: { bot: Bot; onClose: () => void }) {
  const { act } = useWorld();
  const { note } = useAppWindow();
  const now = useNow();
  const [picked, setPicked] = useState<Place | null>(null);
  const [typed, setTyped] = useState("");
  const here = serverNameOf(bot);
  const places: readonly Place[] =
    bot.edition === "java"
      ? [
          ...SERVERS.map(({ id, name, address, motd }) => ({
            server: id,
            name,
            line: address ?? motd,
          })),
          ...entriesOf(now).map(({ name, address }) => ({
            server: "other" as const,
            name,
            address,
            line: address,
          })),
        ]
      : KNOWN.filter((one) => cannotJoin(one) === null).map(({ name, address }) => ({
          server: "other" as const,
          name,
          address,
          line: address,
        }));
  const address = typed.trim().toLowerCase();
  const wrong = address === "" ? null : wrongEntry(address);
  const goal: Place | null =
    address === ""
      ? picked
      : wrong === null
        ? { server: "other", name: knownAt(address)?.name ?? address, address, line: "" }
        : null;
  const move = ({ server, address: at, name }: Place) => {
    act({
      type: "bot-is",
      bot: bot.name,
      change: { server, address: at },
      phrase: `moved ${bot.name} from ${here} to ${name}`,
    });
    // A preset is for one server: it goes by the new one's.
    act({
      type: "pick-preset",
      bot: bot.name,
      id: at !== undefined && knownAt(at) !== undefined ? presetIdOf(at) : null,
    });
    if (isOn(bot)) {
      act({ type: "restart", bot: bot.name });
    }
    note(`${bot.name} plays on ${name} now.`);
    onClose();
  };
  return (
    <Sheet
      name="change-server"
      title={`Where does ${bot.name} play?`}
      onClose={onClose}
      footer={
        <>
          <Button variant="outline" onClick={onClose}>
            Cancel
          </Button>
          <Button
            data-name="move-there"
            className="flex-1"
            disabled={goal === null}
            onClick={() => goal !== null && move(goal)}
          >
            {goal === null ? "Pick a server" : `Move it to ${goal.name}`}
          </Button>
        </>
      }
    >
      <p className="text-muted-foreground">
        Now on {here}. It leaves and joins the other one. Its job goes along; a spot it has there
        doesn't.
      </p>
      <div className="flex flex-col gap-2">
        {places
          .filter(({ name }) => name !== here)
          .map((one) => (
            <ChoiceCard
              key={one.name}
              title={one.name}
              {...(one.line === one.name ? {} : { about: one.line })}
              chosen={address === "" && picked?.name === one.name}
              onChoose={() => {
                setTyped("");
                setPicked(one);
              }}
            >
              <ServerMark id={one.server} />
            </ChoiceCard>
          ))}
      </div>
      <TextField
        name="other-address"
        label="Or another one, by its address"
        mono
        most={259}
        placeholder="play.example.com"
        value={typed}
        problem={wrong}
        onChange={setTyped}
      />
    </Sheet>
  );
}
