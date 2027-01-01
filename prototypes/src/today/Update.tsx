// A newer afkfleet: a quiet row at the foot of the bots' column, on every screen, until somebody has an answer for it.
// It opens a window that says what's new and what happens next. Profile has the same again after "Later".
import { DownloadIcon, TriangleAlertIcon } from "lucide-react";
import { useState } from "react";
import { useTip } from "../frame/window";
import { Sheet } from "../shared/Sheet";
import { Button, cx } from "../shared/ui";
import { NEXT_VERSION, readNow, setNow, useNow } from "./now";

const NEW = [
  "Make jobs of your own in the Workshop, without writing a script.",
  "Bedrock bots stand beside the Java ones.",
  "A bot says why it isn't online, and what helps.",
];

/** Loads for a few seconds, then the app starts again as the newer one. */
function install(): void {
  setNow({ update: "loading", loaded: 0 });
  const timer = window.setInterval(() => {
    const { update, loaded } = readNow();
    if (update !== "loading") {
      window.clearInterval(timer);
    } else if (loaded < 100) {
      setNow({ loaded: Math.min(100, loaded + 7) });
    } else {
      window.clearInterval(timer);
      setNow({ update: "none", version: NEXT_VERSION, justUpdated: true });
    }
  }, 250);
}

/** Over the person's name in the column. `row` and `name` are the column's own classes for a row and its words. */
export function UpdateRow({ row, name, isOpen }: { row: string; name: string; isOpen: boolean }) {
  const { update, loaded } = useNow();
  const tip = useTip();
  const [shown, setShown] = useState(false);
  const words =
    update === "there"
      ? `afkfleet ${NEXT_VERSION} is here`
      : update === "loading"
        ? `Updating… ${loaded} %`
        : update === "failed"
          ? "The update failed"
          : null;
  const Icon = update === "failed" ? TriangleAlertIcon : DownloadIcon;
  return (
    <>
      {words === null ? null : (
        <button
          type="button"
          data-name="update-row"
          aria-label={words}
          onClick={() => setShown(true)}
          className={cx(row, "gap-4 py-1.5 pl-4 text-chosen")}
          {...(isOpen ? {} : tip(words))}
        >
          <Icon
            aria-hidden
            className={cx("size-4.5 shrink-0", update === "failed" && "text-warning")}
          />
          <span className={cx(name, "truncate")}>{words}</span>
        </button>
      )}
      {shown ? <UpdateSheet onClose={() => setShown(false)} /> : null}
    </>
  );
}

export function UpdateSheet({ onClose }: { onClose: () => void }) {
  const { update, loaded, version } = useNow();
  const isLoading = update === "loading";
  const later = () => {
    setNow({ update: "later" });
    onClose();
  };
  return (
    <Sheet
      name="update-sheet"
      local
      title={update === "none" ? `afkfleet ${version}` : `afkfleet ${NEXT_VERSION}`}
      onClose={onClose}
      footer={
        update === "none" ? undefined : isLoading ? (
          <Button
            variant="outline"
            className="flex-1"
            onClick={() => setNow({ update: "there", loaded: 0 })}
          >
            Cancel
          </Button>
        ) : (
          <>
            <Button data-name="update-later" variant="outline" onClick={later}>
              Later
            </Button>
            <Button data-name="update-install" className="flex-1" onClick={install}>
              {update === "failed" ? "Try again" : "Install and restart"}
            </Button>
          </>
        )
      }
    >
      {update === "failed" ? (
        <p role="alert" className="surface-alert">
          The download broke off. Nothing has changed: you still have {version}.
        </p>
      ) : null}
      {update === "none" ? (
        <p>It's installed.</p>
      ) : (
        <>
          <p className="font-semibold">What's new</p>
          <ul className="flex list-disc flex-col gap-1.5 pl-5">
            {NEW.map((one) => (
              <li key={one}>{one}</li>
            ))}
          </ul>
          <p className="text-muted-foreground">
            The app closes for a moment and opens again. Your bots go on meanwhile.
          </p>
        </>
      )}
      {isLoading ? (
        <div className="flex flex-col gap-1.5">
          <div
            role="progressbar"
            aria-label="Downloading"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={loaded}
            className="h-2 overflow-hidden rounded-full bg-muted"
          >
            <div
              className="h-full origin-left bg-primary motion-progress"
              style={{ scale: `${loaded / 100} 1` }}
            />
          </div>
          <p role="status" className="text-note text-muted-foreground">
            Downloading… {loaded} %
          </p>
        </div>
      ) : null}
    </Sheet>
  );
}
