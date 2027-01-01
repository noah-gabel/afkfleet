// One more computer for the bots: what to do there, in three steps with what's typed to copy. It shows up by itself.
import { ExternalLinkIcon, LoaderIcon } from "lucide-react";
import type { ReactNode } from "react";
import { CopyOut } from "../d9/CopyOut";
import { useAppWindow } from "../frame/window";
import { Sheet } from "../shared/Sheet";
import { Button } from "../shared/ui";
import { useNow } from "./now";

const LET_IN =
  "ssh <you>@<server> 'cd ~/afkfleet && docker compose exec -T server /usr/local/bin/afkfleet-server agent create-enrollment-token --config /etc/afkfleet/server.toml' | docker compose run --rm -T --no-deps agent enroll --config /etc/afkfleet/agent.toml";
const START = "docker compose up --detach --wait";

export function AddMachine({
  onClose,
  onOpen,
}: {
  onClose: () => void;
  onOpen: (name: string) => void;
}) {
  const { note } = useAppWindow();
  const { joined } = useNow();
  const [last] = joined.slice(-1);
  const isHere = last !== undefined;
  return (
    <Sheet
      name="add-machine"
      title="Add a machine"
      wide
      onClose={onClose}
      footer={
        <>
          <Button variant="outline" onClick={onClose}>
            {isHere ? "Done" : "Close"}
          </Button>
          {isHere ? (
            <Button
              data-name="open-new-machine"
              className="flex-1"
              onClick={() => onOpen(last.name)}
            >
              Look at {last.name}
            </Button>
          ) : null}
        </>
      }
    >
      <p className="text-muted-foreground">
        Bots run on a computer that's always on, with Linux and Docker. One machine has room for
        about 20 of them.
      </p>
      <Step at={1} title="Get it ready">
        <p>Put afkfleet's files on it and give it a name. The guide goes through it.</p>
        <Button
          data-name="machine-guide"
          variant="outline"
          size="sm"
          className="self-start"
          onClick={() => note("The guide opens in your browser.")}
        >
          <ExternalLinkIcon aria-hidden />
          Open the guide
        </Button>
      </Step>
      <Step at={2} title="Let it into the fleet">
        <p>
          On the new machine, in that folder, with your own names for the two in &lt;&gt;. It
          fetches a key that works once, for 15 minutes, and shows it to nobody.
        </p>
        <Command name="let-in" text={LET_IN} />
      </Step>
      <Step at={3} title="Start it">
        <Command name="start-it" text={START} />
      </Step>
      <output data-name="waits-for-machine" className="flex items-center gap-2 surface-quiet p-3">
        {isHere ? (
          <>
            <span className="font-mono font-semibold">{last.name}</span> is here, and bots can run
            on it.
          </>
        ) : (
          <>
            <LoaderIcon
              aria-hidden
              className="size-4 shrink-0 animate-spin text-muted-foreground"
            />
            It shows up here by itself. You can close this meanwhile.
          </>
        )}
      </output>
    </Sheet>
  );
}

function Step({ at, title, children }: { at: number; title: string; children: ReactNode }) {
  return (
    <section aria-label={title} className="flex flex-col gap-2">
      <h3 className="font-semibold">
        {at}. {title}
      </h3>
      {children}
    </section>
  );
}

function Command({ name, text }: { name: string; text: string }) {
  return (
    <div className="flex flex-wrap items-start gap-2 surface-quiet p-3">
      <code className="min-w-0 flex-1 basis-60 font-mono text-note wrap-anywhere select-text">
        {text}
      </code>
      <CopyOut name={`copy-${name}`} label="Copy the command" text={text} shown short />
    </div>
  );
}
