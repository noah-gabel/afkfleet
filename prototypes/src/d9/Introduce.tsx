// In the first run: the person said their bots play on a server with a preset, so this says what it does on
// their account before the first bot starts. Whatever they answer, it's a switch under Servers later.
import { usePresetSwitch } from "../frame/preset";
import { ServerMark } from "../shared/icons";
import { Button } from "../shared/ui";
import { serverOf } from "../shared/world/jobs";
import type { ServerId } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { OnYourAccount } from "./Account";
import { broughtBy, presetsOf, together } from "./words";

export function Introduce({ server, onDone }: { server: ServerId; onDone: () => void }) {
  const { world } = useWorld();
  const { setOn } = usePresetSwitch();
  const { name } = serverOf(server);
  const answer = (on: boolean) => {
    setOn(on);
    onDone();
  };
  return (
    <>
      <div data-name="introduce-preset" className="flex items-center gap-3">
        <ServerMark id={server} size="size-11" />
        <h1 className="type-title">afkfleet knows {name}</h1>
      </div>
      <p>
        With its preset your bots can do more there:{" "}
        {together(broughtBy(presetsOf(world).servers[server].details))}. This is what it does on
        your account:
      </p>
      <OnYourAccount server={server} />
      <div className="mt-auto flex flex-wrap items-center gap-2 pt-2">
        <Button data-name="switch-it-on" size="lg" onClick={() => answer(true)}>
          Switch it on
        </Button>
        <Button variant="ghost" size="lg" onClick={() => answer(false)}>
          Not now
        </Button>
        <span className="text-note text-muted-foreground">You can change it under Servers.</span>
      </div>
    </>
  );
}
