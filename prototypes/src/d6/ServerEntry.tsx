// The saved server entry: two values to copy into the game, and the game's own "Add Server" dialog beside
// them, in a drawing of ours, so nobody has to look for where they go. Whoever clicks it later without having
// pressed "Play as this bot" reaches nobody, so that rule stands large, with what the game says then.
import { ExternalLinkIcon } from "lucide-react";
import { CopyOut } from "../d9/CopyOut";
import { useAppWindow } from "../frame/window";
import { StepHead } from "../shared/StepHead";
import { Button } from "../shared/ui";
import { ENTRY_NAME, type LauncherId, LOCAL_ADDRESS } from "../shared/world/setup";
import { HERE_FIRST, launchersAt, NOT_FIRST } from "./words";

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

/**
 * Both values: on the page that asks for them, and on the next one, where the game is open. One line each, so
 * that both and what's done after them are seen at once in a small window.
 */
export const EntryValues = () => (
  <dl
    data-name="entry-values"
    data-todo
    className="flex flex-col gap-1.5 surface-quiet px-3 py-2 [&>div]:flex [&>div]:flex-wrap [&>div]:items-center [&>div]:gap-x-3"
  >
    <EntryValue name="entry-name" label="Server Name" value={ENTRY_NAME} />
    <EntryValue name="entry-address" label="Server Address" value={LOCAL_ADDRESS} />
  </dl>
);

const EntryValue = ({ name, label, value }: { name: string; label: string; value: string }) => (
  <div data-name={name}>
    <dt className="basis-24 text-note text-muted-foreground">{label}</dt>
    <dd className="contents">
      <span className="min-w-0 flex-1 font-mono font-semibold select-text">{value}</span>
      <CopyOut
        name={`copy-${name}`}
        label={`Copy ${label.toLowerCase()}`}
        text={value}
        shown
        short
      />
    </dd>
  </div>
);

/** The way into a launcher the app can open, and nothing more; nothing where it can't. */
export function OpenLauncher({ launcher, version }: { launcher: LauncherId; version: string }) {
  const { note } = useAppWindow();
  const { short, opens } = launchersAt(version)[launcher];
  return opens !== true ? null : (
    <Button
      data-name="open-launcher"
      variant="outline"
      size="sm"
      onClick={() => note(`It would open ${short}. The prototype starts nothing.`)}
    >
      <ExternalLinkIcon aria-hidden />
      Open {short}
    </Button>
  );
}

/** What's true about the port, wherever its address stands. */
export const PORT_LINE =
  "Only programs on this PC can reach it, and only while afkfleet waits for your game.";

/** `isAgain`: it was done for an older version, so the entry may be there already. */
export function ServerEntry({
  launcher,
  version,
  isAgain,
}: {
  launcher: LauncherId;
  version: string;
  isAgain: boolean;
}) {
  const { once, start, later } = launchersAt(version)[launcher];
  return (
    <>
      <StepHead
        title={isAgain ? `Look for ${ENTRY_NAME} in Minecraft` : "Add a server in Minecraft"}
        {...(once === undefined || isAgain ? {} : { line: once })}
      />
      <div data-name="server-entry" className="flex flex-col gap-3">
        <div data-todo className="flex flex-col gap-1">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <p className="font-semibold">1. Start Minecraft {version}</p>
            <OpenLauncher launcher={launcher} version={version} />
          </div>
          {start === undefined ? null : <p>{start}</p>}
        </div>
        <div className="flex flex-col gap-1.5">
          <p className="font-semibold">
            {isAgain
              ? `2. Multiplayer. No ${ENTRY_NAME} there? Add Server:`
              : "2. In the game: Multiplayer, then Add Server"}
          </p>
          <EntryValues />
        </div>
        {/* Before the drawing: in a small window what comes after it is out of sight. */}
        <div data-name="here-first" data-todo className="flex flex-col gap-0.5 surface-alert">
          <p className="font-semibold">{HERE_FIRST}</p>
          {isAgain ? null : <p>{NOT_FIRST}</p>}
        </div>
        <div className="flex flex-col gap-2">
          <AddServer />
          <p className="text-note text-muted-foreground">
            The address is this PC itself, and it stays the same. {PORT_LINE}
          </p>
          {later === undefined ? null : (
            <p data-name="comes-later" className="text-note text-muted-foreground">
              {later}
            </p>
          )}
        </div>
      </div>
    </>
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
        A drawing of the game's window.
      </figcaption>
    </figure>
  );
}

/** The page the game shows after a test: its title sounds like a fault, and the line under it is ours. */
export function FailedToConnect({ line }: { line: string }) {
  return (
    <figure data-name="failed-to-connect-drawing" className="flex flex-col gap-1">
      <div
        role="img"
        aria-label={`The game's page: Failed to connect to the server, and under it: ${line}`}
        className="flex flex-col items-center gap-3 rounded-lg bg-game-scene px-4 py-4 text-center font-mono text-xs text-game-fg select-none"
      >
        <span className="font-semibold">Failed to connect to the server</span>
        <span data-name="game-line" className="max-w-72">
          {line}
        </span>
        <span className="flex w-full max-w-56">
          <span className={KEY}>Back to Server List</span>
        </span>
      </div>
      <figcaption className="text-note text-muted-foreground">
        A drawing of the game's window.
      </figcaption>
    </figure>
  );
}
