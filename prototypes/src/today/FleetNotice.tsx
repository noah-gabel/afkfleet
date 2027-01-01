// How the fleet's server is doing, in one line over whatever screen is open, and only while something is wrong. What
// it means for the person comes first; where they can do something about it, that's beside it.
import { CloudOffIcon, HourglassIcon, RefreshCwOffIcon, ShieldAlertIcon } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { useComing } from "../shared/motion/useComing";
import { useShell } from "../shared/shell";
import { Button } from "../shared/ui";
import { isLost } from "../shared/world/facts";
import { useWorld } from "../shared/world/world";
import { type Link, setNow, useNow } from "./now";
import { useCountdown } from "./useCountdown";

/** How long a try takes here, in ms. */
const TRIES = 1_200;

type What = "lost" | Exclude<Link, "ok">;
const ICONS = {
  lost: CloudOffIcon,
  certificate: ShieldAlertIcon,
  busy: HourglassIcon,
  paused: RefreshCwOffIcon,
  crowded: RefreshCwOffIcon,
  "old-server": RefreshCwOffIcon,
} as const;

/** `isAtConnection`: where the certificate is looked at, its own row says it. */
export function FleetNotice({ isAtConnection }: { isAtConnection: boolean }) {
  const { world } = useWorld();
  const { link } = useNow();
  const what: What | null =
    link === "certificate" ? link : isLost(world) ? "lost" : link === "ok" ? null : link;
  return what === null || (what === "certificate" && isAtConnection) ? null : (
    <Line key={what} what={what} />
  );
}

function Line({ what }: { what: What }) {
  const coming = useComing<HTMLDivElement>();
  const Icon = ICONS[what];
  const isUrgent = what === "lost" || what === "certificate";
  return (
    <div
      ref={coming}
      data-name="fleet-notice"
      role="status"
      className={`flex flex-wrap items-center gap-x-3 gap-y-1.5 ${isUrgent ? "surface-alert" : "surface-quiet px-3 py-2"}`}
    >
      <Icon
        aria-hidden
        className={`size-4 shrink-0 ${isUrgent ? "text-warning" : "text-muted-foreground"}`}
      />
      <Words what={what} />
    </div>
  );
}

const Text = ({ children }: { children: ReactNode }) => (
  <p className="min-w-0 flex-1 basis-56">{children}</p>
);

function Words({ what }: { what: What }) {
  const { openPlace } = useShell();
  switch (what) {
    case "lost":
      return <Lost />;
    case "busy":
      return <Busy />;
    case "certificate":
      return (
        <>
          <Text>
            <span className="font-semibold">This PC doesn't know the fleet's server any more.</span>{" "}
            Its certificate is another one, so nothing is sent there until you've looked at it.
          </Text>
          <Button size="sm" variant="outline" onClick={() => openPlace("connection")}>
            Look at it
          </Button>
        </>
      );
    case "paused":
      return <Text>Nothing new comes at the moment. It goes on by itself.</Text>;
    case "crowded":
      return (
        <>
          <Text>
            afkfleet is open in too many places with your sign-in, so nothing new comes here. Close
            it somewhere else.
          </Text>
          <Again onDone={() => setNow({ link: "ok" })} />
        </>
      );
    case "old-server":
      return (
        <Text>
          The fleet's server is older than this app, so some things are missing here. An admin can
          update it.
        </Text>
      );
  }
}

function Lost() {
  const { act } = useWorld();
  const left = useCountdown(10, true);
  return (
    <>
      <Text>
        <span className="font-semibold">No connection to the fleet.</span> You see what was last
        known, and nothing can be changed. It tries again in {left} s.
      </Text>
      <Again onDone={() => act({ type: "make-fact", what: "fleet-back", bot: "" })} />
    </>
  );
}

function Busy() {
  const left = useCountdown(12);
  useEffect(() => {
    if (left === 0) {
      setNow({ link: "ok" });
    }
  }, [left]);
  return <Text>The fleet's server has a lot to do. This goes on in {left} s.</Text>;
}

/** Tries at once. Here it works. */
function Again({ onDone }: { onDone: () => void }) {
  const [isBusy, setBusy] = useState(false);
  useEffect(() => {
    if (!isBusy) {
      return;
    }
    const timer = window.setTimeout(onDone, TRIES);
    return () => window.clearTimeout(timer);
  }, [isBusy, onDone]);
  return (
    <Button
      data-name="try-now"
      size="sm"
      variant="outline"
      aria-disabled={isBusy}
      onClick={() => setBusy(true)}
    >
      {isBusy ? "Trying…" : "Try now"}
    </Button>
  );
}
