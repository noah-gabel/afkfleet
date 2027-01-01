// What one of the person's bots sees at this moment, for whoever writes a job: the window that's open, or the one a
// command opens, and what it carries, each slot with the number a script calls it by. Nothing on the server is clicked.
import { CopyIcon, LoaderCircleIcon } from "lucide-react";
import { useEffect, useState } from "react";
import { GameMenu } from "../d9/GameMenu";
import { Refused, useRefused } from "../d9/Looks";
import { presetsOf } from "../d9/words";
import { TextField } from "../d10/fields";
import { copyText } from "../frame/copy";
import { useAppWindow } from "../frame/window";
import { Sheet } from "../shared/Sheet";
import { Button, Segmented, Select } from "../shared/ui";
import { carried } from "../shared/world/facts";
import type { MenuButton } from "../shared/world/presets";
import { useWorld } from "../shared/world/world";

/** A script counts the bag's rows from 9 to 35, and the hotbar after them. */
const HOTBAR = 9;
const OWN_SLOTS = 36;
type What = "window" | "carries";

export function Sees({ bot: given, onClose }: { bot: string | null; onClose: () => void }) {
  const { world, act } = useWorld();
  const mine = world.bots.filter((one) => one.sharedBy === null && one.turns !== null);
  const [name, setName] = useState(
    given ?? mine.find(({ state }) => state === "online")?.name ?? mine[0]?.name ?? "",
  );
  const [what, setWhat] = useState<What>("window");
  const [typed, setTyped] = useState("");
  const bot = world.bots.find((one) => one.name === name);
  const refusedOf = useRefused();
  const { look } = presetsOf(world);
  const own = look?.bot === name ? look : null;
  // What was opened is closed again with the sheet.
  useEffect(() => () => act({ type: "look-over" }), [act]);
  const why = bot === undefined ? "You need a bot of your own for it." : refusedOf(bot, "menu");
  const isOpening = own !== null && own.state !== "open";
  const opened = own?.state === "open" ? own.opened : null;
  return (
    <Sheet name="bot-sees" title="What a bot sees" wide local onClose={onClose}>
      <div className="flex flex-wrap items-end justify-between gap-3">
        {mine.length > 1 && given === null ? (
          <Select
            label="Which bot"
            value={name}
            onChange={({ target }) => {
              act({ type: "look-over" });
              setName(target.value);
            }}
          >
            {mine.map((one) => (
              <option key={one.name} value={one.name}>
                {one.name}
                {one.state === "online" ? "" : ", not online"}
              </option>
            ))}
          </Select>
        ) : (
          <p className="font-mono font-semibold">{name}</p>
        )}
        <Segmented<What>
          label="What to look at"
          values={[
            { value: "window", label: "Open window" },
            { value: "carries", label: "What it carries" },
          ]}
          value={what}
          onChange={setWhat}
        />
      </div>
      {bot === undefined || bot.state !== "online" ? (
        <Refused>{bot === undefined ? why : `${name} isn't online, so it sees nothing.`}</Refused>
      ) : what === "carries" ? (
        <Numbered
          key="carries"
          title="The bag, and the hotbar in the last row"
          from={HOTBAR}
          slots={[...carried(bot).slice(HOTBAR, OWN_SLOTS), ...carried(bot).slice(0, HOTBAR)].map(
            (item) =>
              item === null ? null : { name: `${item.count} × ${item.name}`, item: item.name },
          )}
          says={(at) => `inventory.slot(${at})`}
        />
      ) : opened?.what === "menu" ? (
        <>
          <Numbered
            key={opened.title}
            title={opened.title}
            slots={opened.slots}
            says={(at) => `menu.slot(${at})`}
          />
          <Button
            variant="outline"
            size="sm"
            className="self-start"
            onClick={() => act({ type: "look-over" })}
          >
            Close this window
          </Button>
        </>
      ) : isOpening ? (
        <p role="status" className="flex items-center gap-2">
          <LoaderCircleIcon aria-hidden className="size-4 animate-spin text-primary" />
          {own.state === "waits"
            ? `${name} finishes what it's doing first. Then it opens.`
            : `${name} types ${own.command}…`}
        </p>
      ) : (
        <>
          <p>
            {opened?.what === "said"
              ? `No window opened. The server said: “${opened.text}”`
              : "No window is open right now."}
          </p>
          <form
            className="flex flex-wrap items-end gap-2"
            onSubmit={(event) => {
              event.preventDefault();
              if (typed.startsWith("/") && why === null) {
                act({ type: "look-menu", bot: name, command: typed.trim() });
              }
            }}
          >
            <div className="min-w-0 flex-1 basis-48">
              <TextField
                name="sees-command"
                label="Open one with a command"
                mono
                most={256}
                placeholder="/sell"
                value={typed}
                onChange={setTyped}
              />
            </div>
            <Button
              data-name="sees-open"
              variant="outline"
              disabled={!typed.startsWith("/") || why !== null}
              onClick={() => act({ type: "look-menu", bot: name, command: typed.trim() })}
            >
              Open it
            </Button>
          </form>
          {why === null ? null : <Refused>{why}</Refused>}
        </>
      )}
      <p className="mt-auto text-note text-muted-foreground">
        Nothing is clicked in it, and {name}'s own job waits only while a window is open. Books,
        jukeboxes and lecterns can't be read.
      </p>
    </Sheet>
  );
}

/** The slots as the game draws them; the one that's pressed says what a script calls it. */
function Numbered({
  title,
  slots,
  from = 0,
  says,
}: {
  title: string;
  slots: readonly (MenuButton | null)[];
  /** What the first one is counted as. */
  from?: number;
  says: (at: number) => string;
}) {
  const { note } = useAppWindow();
  const [picked, setPicked] = useState<number | null>(null);
  const first = slots.findIndex((one) => one !== null);
  const at = picked ?? first;
  const is = slots[at] ?? null;
  return (
    <>
      <GameMenu
        title={title}
        slots={slots}
        now={is?.name ?? ""}
        onPick={(button, slot) => setPicked(slot ?? slots.findIndex((one) => one?.name === button))}
      />
      {is === null ? (
        <p>Nothing is in it.</p>
      ) : (
        <div
          data-name="slot-says"
          className="flex flex-wrap items-center gap-x-3 gap-y-2 surface-quiet p-3"
        >
          <span className="flex min-w-0 flex-1 basis-48 flex-col">
            <span className="font-semibold">{is.name}</span>
            <span className="text-note text-muted-foreground">
              Slot {at + from}: row {Math.floor(at / 9) + 1}, {(at % 9) + 1} from the left.{" "}
              {is.item}
            </span>
          </span>
          <Button
            data-name="copy-slot"
            variant="outline"
            size="sm"
            onClick={() =>
              void copyText(says(at + from)).then((worked) =>
                note(worked ? `${says(at + from)} is copied.` : "It couldn't be copied."),
              )
            }
          >
            <CopyIcon aria-hidden />
            <span className="font-mono">{says(at + from)}</span>
          </Button>
        </div>
      )}
    </>
  );
}
