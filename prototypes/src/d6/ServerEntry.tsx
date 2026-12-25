// The saved server entry: two values to copy into the game, and the game's own "Add Server" dialog beside
// them, in a drawing of ours, so nobody has to look for where they go.
import { CopyOut } from "../d9/CopyOut";
import { ENTRY_NAME, LOCAL_ADDRESS } from "../shared/world/setup";

/** One value to copy, with what it's called in the game. */
export function CopyValue({ name, label, value }: { name: string; label: string; value: string }) {
  return (
    <div
      data-name={name}
      className="flex flex-wrap items-center gap-x-3 gap-y-1 surface-quiet px-3 py-2"
    >
      <span className="flex min-w-0 flex-1 flex-col">
        <span className="text-note text-muted-foreground">{label}</span>
        <span className="font-mono font-semibold select-text">{value}</span>
      </span>
      <CopyOut name={`copy-${name}`} label={`Copy ${label.toLowerCase()}`} text={value} shown />
    </div>
  );
}

export function ServerEntry() {
  return (
    <div data-name="server-entry" className="flex flex-col gap-2.5">
      <CopyValue name="entry-name" label="Server Name" value={ENTRY_NAME} />
      <CopyValue name="entry-address" label="Server Address" value={LOCAL_ADDRESS} />
      <AddServer />
      <p className="text-note text-muted-foreground">
        The address is this PC itself. Nobody else can reach it, and it stays the same.
      </p>
    </div>
  );
}

const FIELD = "w-full border border-game-fg bg-game-panel px-2 py-1 text-left";
const KEY = "flex-1 bg-game-head py-1 text-center";

/** The game's dialog as we draw it: nothing in it can be pressed. */
function AddServer() {
  return (
    <figure data-name="add-server-drawing" className="flex flex-col gap-1">
      <div
        role="img"
        aria-label={`The game's Add Server window: ${ENTRY_NAME} under Server Name, ${LOCAL_ADDRESS} under Server Address, then Done`}
        className="flex flex-col items-center gap-2 rounded-lg bg-game-scene px-4 py-3 font-mono text-xs text-game-fg select-none"
      >
        <span className="font-semibold">Edit Server Info</span>
        <span className="flex w-full max-w-64 flex-col gap-1">
          Server Name
          <span className={FIELD}>{ENTRY_NAME}</span>
        </span>
        <span className="flex w-full max-w-64 flex-col gap-1">
          Server Address
          <span className={FIELD}>{LOCAL_ADDRESS}</span>
        </span>
        <span className="mt-1 flex w-full max-w-64 gap-2">
          <span className={KEY}>Done</span>
          <span className={KEY}>Cancel</span>
        </span>
      </div>
      <figcaption className="text-note text-muted-foreground">
        In Minecraft: Multiplayer, then Add Server. This is a drawing of its window.
      </figcaption>
    </figure>
  );
}
