// What stands in the app's place: nobody answers when it starts, or the app itself broke. One card in the middle, which
// says what that means for the bots and has the one thing to press.
import { CloudOffIcon, UnplugIcon } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { CopyOut } from "../d9/CopyOut";
import { Logo, Wordmark } from "../shared/Brand";
import { Button } from "../shared/ui";
import { useWorld } from "../shared/world/world";
import { setNow } from "./now";
import { useCountdown } from "./useCountdown";

function Card({
  name,
  icon,
  title,
  children,
  footer,
}: {
  name: string;
  icon: ReactNode;
  title: string;
  children: ReactNode;
  footer: ReactNode;
}) {
  return (
    <main data-name={name} className="flex h-full overflow-y-auto p-4">
      <div className="m-auto flex w-full max-w-md flex-col gap-4">
        <span className="flex items-center gap-2 text-base tracking-tight">
          <Logo />
          <Wordmark />
        </span>
        <div role="alert" className="flex flex-col gap-3 surface-sheet p-5">
          {icon}
          <h1 className="type-title">{title}</h1>
          {children}
          <div className="flex flex-wrap gap-2 pt-1">{footer}</div>
        </div>
      </div>
    </main>
  );
}

/** The app was opened, and the fleet's server doesn't answer. */
export function SilentStart() {
  const { act } = useWorld();
  const [isBusy, setBusy] = useState(true);
  const left = useCountdown(10, true);
  const [isAsked, setAsked] = useState(false);
  useEffect(() => {
    if (!isBusy) {
      return;
    }
    const timer = window.setTimeout(
      () => (isAsked ? setNow({ atDoor: null }) : setBusy(false)),
      1_400,
    );
    return () => window.clearTimeout(timer);
  }, [isBusy, isAsked]);
  if (isBusy && !isAsked) {
    return (
      <main data-name="reaching" className="flex h-full flex-col items-center justify-center gap-3">
        <span className="flex items-center gap-2 text-xl tracking-tight">
          <Logo />
          <Wordmark />
        </span>
        <p role="status" className="text-muted-foreground">
          Reaching your fleet…
        </p>
      </main>
    );
  }
  return (
    <Card
      name="silent-start"
      icon={<CloudOffIcon aria-hidden className="size-6 text-warning" />}
      title="Your fleet doesn't answer"
      footer={
        <>
          <Button
            data-name="try-start"
            className="flex-1"
            aria-disabled={isBusy}
            onClick={() => {
              setAsked(true);
              setBusy(true);
            }}
          >
            {isBusy ? "Trying…" : "Try now"}
          </Button>
          <Button
            data-name="other-fleet"
            variant="outline"
            onClick={() => {
              setNow({ atDoor: null });
              act({ type: "setup", step: { do: "sign-out", forget: true } });
            }}
          >
            Use another address
          </Button>
        </>
      }
    >
      <p>
        If other pages don't open either, it's your internet. Otherwise it's the fleet's server:
        whoever runs it can help.
      </p>
      <p className="text-muted-foreground">You're still signed in. It tries again in {left} s.</p>
    </Card>
  );
}

const ERROR_ID = "app-7f3a-91c2";

/** The app itself broke. The bots don't run in it. */
export function Broken() {
  return (
    <Card
      name="app-broke"
      icon={<UnplugIcon aria-hidden className="size-6 text-warning" />}
      title="Something in afkfleet broke"
      footer={
        <Button
          data-name="open-again"
          className="flex-1"
          onClick={() => setNow({ isBroken: false })}
        >
          Open it again
        </Button>
      }
    >
      <p>Only this window is affected. Your bots go on.</p>
      <div className="flex items-center justify-between gap-2 surface-quiet px-3 py-2">
        <span className="flex flex-col">
          <span className="text-note text-muted-foreground">
            If it happens again, tell an admin
          </span>
          <span className="font-mono font-semibold select-text">{ERROR_ID}</span>
        </span>
        <CopyOut name="copy-error-id" label="Copy the error ID" text={ERROR_ID} shown short />
      </div>
    </Card>
  );
}
