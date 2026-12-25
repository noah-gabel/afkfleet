// "This PC", under Profile (D6): what belongs to the PC and not to the account, so another PC starts empty.
import { useState } from "react";
import { usePc } from "../frame/pc";
import { Setting } from "../shared/screens/Setting";
import { Button, Rows } from "../shared/ui";
import { isOutdated } from "../shared/world/setup";
import { useWorld } from "../shared/world/world";
import { areOn, GamePictures, sourceWords } from "./GamePictures";
import { minecraftLine, SHOW_ITEMS } from "./words";
import { type MinecraftStep, YourMinecraft } from "./YourMinecraft";

export function ThisPc() {
  const { world, act } = useWorld();
  const { option } = usePc();
  const [open, setOpen] = useState<MinecraftStep | "pictures" | null>(null);
  const { setup } = world;
  if (setup === null) {
    return null;
  }
  const { minecraft, pictures, list } = setup;
  const on = areOn(pictures);
  const isOld = isOutdated(setup);
  return (
    <section data-name="this-pc" aria-label="This PC" className="flex flex-col gap-2">
      <h2 className="type-section">This PC</h2>
      <p className="text-muted-foreground">
        Kept on this PC only. On another one you set it up again.
      </p>
      <Rows>
        <Setting
          name="Your Minecraft"
          now={
            minecraft === null
              ? "Not set up. It's how you play as a bot yourself"
              : isOld
                ? `${minecraftLine(minecraft)}. ${minecraft.workedAt === null ? "Set up" : "Tested"} with ${minecraft.version}, and the bots play on ${setup.version} now`
                : `${minecraftLine(minecraft)}. ${minecraft.workedAt === null ? "Not tested yet" : "It works"}`
          }
        >
          {minecraft === null ? (
            <Button
              data-name="set-up-minecraft"
              variant="outline"
              size="sm"
              onClick={() => setOpen("which")}
            >
              Set it up
            </Button>
          ) : isOld ? (
            <Button data-name="renew-minecraft" size="sm" onClick={() => setOpen("needs")}>
              Set it up for {setup.version}
            </Button>
          ) : (
            <span className="flex gap-2">
              <Button
                data-name="change-minecraft"
                variant="outline"
                size="sm"
                onClick={() => setOpen("which")}
              >
                Change
              </Button>
              <Button
                data-name="test-minecraft"
                variant="outline"
                size="sm"
                onClick={() => setOpen("test")}
              >
                Test it
              </Button>
            </span>
          )}
        </Setting>
        <Setting
          name={SHOW_ITEMS}
          now={
            on && pictures !== null && pictures !== "declined"
              ? `On. ${sourceWords(pictures)}`
              : "Off. Items and hearts are afkfleet's own drawings"
          }
        >
          <Button
            data-name="change-pictures"
            variant="outline"
            size="sm"
            onClick={() => setOpen("pictures")}
          >
            {on ? "Change" : "Look"}
          </Button>
        </Setting>
        {option === "b" ? (
          <Setting
            name="Getting started"
            now="The list on the overview that leads through the setup"
          >
            <Button
              data-name="show-list"
              variant="outline"
              size="sm"
              aria-pressed={list === "asked"}
              onClick={() =>
                act({
                  type: "setup",
                  step: { do: "list", is: list === "asked" ? "away" : "asked" },
                })
              }
            >
              {list === "asked" ? "Hide the list" : "Show the list"}
            </Button>
          </Setting>
        ) : null}
      </Rows>
      {open === null ? null : open === "pictures" ? (
        <GamePictures onClose={() => setOpen(null)} />
      ) : (
        <YourMinecraft at={open} onClose={() => setOpen(null)} />
      )}
    </section>
  );
}

/** Option C: under an inventory, one quiet line that offers the pictures until somebody answers it. */
export function PicturesOffer() {
  const { world, act } = useWorld();
  const [open, setOpen] = useState(false);
  if (world.setup?.pictures !== null && !open) {
    return null;
  }
  return (
    <p data-name="pictures-offer" className="mt-2 flex flex-wrap items-center gap-x-3 rule-t pt-2">
      <span className="min-w-0 flex-1 basis-48 text-note text-muted-foreground">
        These are afkfleet's drawings.
      </span>
      <Button
        data-name="offer-pictures"
        variant="link"
        size="sm"
        className="px-0!"
        onClick={() => setOpen(true)}
      >
        {SHOW_ITEMS}
      </Button>
      <Button
        data-name="decline-pictures"
        variant="ghost"
        size="sm"
        onClick={() => act({ type: "setup", step: { do: "pictures", from: "declined" } })}
      >
        No, thanks
      </Button>
      {open ? <GamePictures onClose={() => setOpen(false)} /> : null}
    </p>
  );
}
