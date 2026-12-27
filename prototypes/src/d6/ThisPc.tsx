// "This PC", under Profile (D6): what belongs to the PC and not to the account, so another PC starts empty.
import { useState } from "react";
import { Setting } from "../shared/screens/Setting";
import { Button, Rows } from "../shared/ui";
import { hasOldPictures, isOutdated, type SetupWorld } from "../shared/world/setup";
import { useWorld } from "../shared/world/world";
import { areOn, GamePictures, sourceWords } from "./GamePictures";
import { minecraftLine, renewWords, SHOW_ITEMS } from "./words";
import { type MinecraftStep, YourMinecraft } from "./YourMinecraft";

export function ThisPc() {
  const { world } = useWorld();
  const [open, setOpen] = useState<MinecraftStep | "pictures" | null>(null);
  const { setup } = world;
  if (setup === null) {
    return null;
  }
  const { minecraft, pictures } = setup;
  const on = areOn(pictures);
  const isOld = isOutdated(setup);
  const oldPictures = hasOldPictures(setup);
  return (
    <section data-name="this-pc" aria-label="This PC" className="flex flex-col gap-2">
      <h2 className="type-section">This PC</h2>
      <p className="text-muted-foreground">
        Kept on this PC only. On another one you set it up again.
      </p>
      {isOld || oldPictures ? <NewVersion setup={setup} onOpen={setOpen} /> : null}
      <Rows>
        <Setting
          name="Your Minecraft"
          now={
            minecraft === null
              ? "Not set up. It's how you play as a bot yourself"
              : isOld
                ? `${minecraftLine(minecraft)}. ${minecraft.workedAt === null ? "Set up" : "Tested"} with ${minecraft.version}`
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
              {/* For another version the notice has it. */}
              {isOld ? null : (
                <Button
                  data-name="test-minecraft"
                  variant="outline"
                  size="sm"
                  onClick={() => setOpen("test")}
                >
                  Test it
                </Button>
              )}
            </span>
          )}
        </Setting>
        <Setting
          name={SHOW_ITEMS}
          now={
            on && pictures !== null && pictures !== "declined"
              ? `On. ${sourceWords(pictures)}${oldPictures ? `, version ${setup.picturesVersion}` : ""}`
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
      </Rows>
      {open === null ? null : open === "pictures" ? (
        <GamePictures onClose={() => setOpen(null)} />
      ) : (
        <YourMinecraft at={open} onClose={() => setOpen(null)} />
      )}
    </section>
  );
}

/**
 * The bots moved to another Minecraft version (D6-25): what on this PC is still the old one's, in one notice,
 * each with its own button.
 */
function NewVersion({
  setup,
  onOpen,
}: {
  setup: SetupWorld;
  onOpen: (what: MinecraftStep | "pictures") => void;
}) {
  const { minecraft, picturesVersion, version } = setup;
  return (
    <div data-name="new-version" className="flex flex-col gap-2.5 surface-alert">
      <p className="font-semibold">The bots play on Minecraft {version} now</p>
      {minecraft === null || !isOutdated(setup) ? null : (
        <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
          <p className="min-w-0 flex-1 basis-56">
            Your Minecraft has to be tested again:{" "}
            {minecraft.workedAt === null ? "it was set up for" : "it was tested with"}{" "}
            {minecraft.version}. Until then, “Play as this bot” asks for the test first.
          </p>
          <Button data-name="renew-minecraft" size="sm" onClick={() => onOpen("needs")}>
            {renewWords(minecraft.launcher, version)}
          </Button>
        </div>
      )}
      {hasOldPictures(setup) ? (
        <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
          <p className="min-w-0 flex-1 basis-56">
            The pictures are {picturesVersion}'s. They stay until you get the new ones. An item they
            don't have is afkfleet's own drawing.
          </p>
          <Button data-name="renew-pictures" size="sm" onClick={() => onOpen("pictures")}>
            Get the new pictures
          </Button>
        </div>
      ) : null}
    </div>
  );
}
