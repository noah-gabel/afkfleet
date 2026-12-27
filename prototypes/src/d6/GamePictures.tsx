// The game's own pictures (D6, Plan.md P18.9): asked once, then one file in two known places, a download
// from Mojang, or a file the person picks. On a PC with neither of those places there's nowhere to look, so it
// says that and offers the other two at once. Everything here is made up: the prototype looks nowhere, loads
// nothing and opens no file. In the user's own file the pictures then really change; the friends' file has
// none, and says so.
import { CircleCheckIcon, FileIcon } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { usePc } from "../frame/pc";
import { ItemSlot } from "../shared/bot/Inventory";
import { VitalRow } from "../shared/bot/Vitals";
import { arrive, arriveInOrder } from "../shared/motion/acts";
import { HAS_TEXTURES, PicturesContext } from "../shared/pictures/Pixels";
import { Sheet } from "../shared/Sheet";
import { StepHead } from "../shared/StepHead";
import { Button, cx } from "../shared/ui";
import { made } from "../shared/world/items";
import { botsVersion } from "../shared/world/jobs";
import { hasOldPictures, type PictureSource, type SetupWorld } from "../shared/world/setup";
import { useWorld } from "../shared/world/world";
import { LOOKS_IN, SHOW_ITEMS } from "./words";

/** How large the download is, and how long it takes on the world's clock. */
const MEGABYTES = 43;
const LOADS = 90;
/** How long a look and a check take, in real milliseconds. */
const LOOKS = 1_200;

/** `renew`: they're on, and another version's than the bots play on. */
type Phase = "ask" | "renew" | "looking" | "missing" | "loading" | "checking" | "on";

/** Whether the pictures are the game's now. */
export const areOn = (pictures: SetupWorld["pictures"] | undefined): boolean =>
  pictures != null && pictures !== "declined";

export function sourceWords(from: PictureSource): string {
  switch (from) {
    case "found":
      return "From Minecraft's own file on this PC";
    case "download":
      return "Downloaded from Mojang";
    case "file":
      return "From the file you chose";
  }
}

export function GamePictures({
  onClose,
  done = "Done",
}: {
  onClose: () => void;
  /** What the way out is called once the pictures are on. */
  done?: string;
}) {
  const { world, act } = useWorld();
  const { has } = usePc();
  const pictures = world.setup?.pictures ?? null;
  const version = botsVersion(world);
  const old =
    world.setup !== null && hasOldPictures(world.setup) ? world.setup.picturesVersion : null;
  const [phase, setPhase] = useState<Phase>(
    old !== null ? "renew" : areOn(pictures) ? "on" : "ask",
  );
  /** They come on in this sheet, and not before it. */
  const [wasAsked] = useState(phase !== "on");
  /** New ones in the place of old ones, which stay until then. */
  const [isRenewed] = useState(phase === "renew");
  /** Since when it loads, on the world's clock. */
  const [since, setSince] = useState(0);
  const places = LOOKS_IN[has];
  const canLook = places.length > 0;
  const hasJar = canLook && world.setup?.noJar !== true;
  const start: Phase = isRenewed ? "renew" : "ask";
  /** What the download and the file are chosen on. */
  const ways: Phase = canLook ? "missing" : start;
  const set = (from: SetupWorld["pictures"]) =>
    act({ type: "setup", step: { do: "pictures", from } });

  useEffect(() => {
    if (phase !== "looking" && phase !== "checking") {
      return;
    }
    const timer = window.setTimeout(() => {
      if (phase === "looking" && !hasJar) {
        setPhase("missing");
        return;
      }
      act({
        type: "setup",
        step: { do: "pictures", from: phase === "looking" ? "found" : "file" },
      });
      setPhase("on");
    }, LOOKS);
    return () => window.clearTimeout(timer);
  }, [phase, hasJar, act]);

  const loaded = phase === "loading" ? Math.min(1, (world.clock - since) / LOADS) : 0;
  const isLoaded = loaded >= 1;
  useEffect(() => {
    if (isLoaded) {
      act({ type: "setup", step: { do: "pictures", from: "download" } });
      setPhase("on");
    }
  }, [isLoaded, act]);

  const keepDrawn = () => {
    set("declined");
    onClose();
  };
  const no = isRenewed ? (
    <Button data-name="keep-old" variant="outline" onClick={onClose}>
      Keep the old ones for now
    </Button>
  ) : (
    <Button data-name="keep-drawn" variant="outline" onClick={keepDrawn}>
      No, keep the drawn ones
    </Button>
  );
  const file = (
    <Button data-name="choose-file" variant="ghost" onClick={() => setPhase("checking")}>
      Choose a file
    </Button>
  );
  /** The ways without a place to look at. */
  const elsewhere = (
    <div className="flex flex-col gap-2">
      <Button
        data-name="download"
        onClick={() => {
          setSince(world.clock);
          setPhase("loading");
        }}
      >
        Download from Mojang ({MEGABYTES} MB)
      </Button>
      {no}
      {file}
    </div>
  );
  const isLooking = phase === "looking" || phase === "checking" || phase === "loading";
  return (
    <Sheet name="game-pictures" title="Items as in Minecraft" onClose={onClose}>
      {isLooking || phase === "on" ? <TheFile isFound={phase === "on"} version={version} /> : null}
      {phase === "renew" ? (
        <>
          <StepHead
            key="renew"
            title={`Get the pictures of Minecraft ${version}`}
            line={`Yours are ${old ?? "an older version"}'s. They stay until the new ones are here.`}
          />
          {canLook ? (
            <div className="flex flex-col gap-2">
              <Button data-name="look-here" onClick={() => setPhase("looking")}>
                Look on this PC
              </Button>
              {no}
            </div>
          ) : (
            <>
              <NowhereToLook />
              {elsewhere}
            </>
          )}
          <Button data-name="keep-drawn" variant="ghost" onClick={keepDrawn}>
            Go back to the drawn ones
          </Button>
          {canLook ? <WhereItLooks version={version} places={places} /> : null}
        </>
      ) : phase === "ask" ? (
        <>
          <StepHead
            key="ask"
            title={`${SHOW_ITEMS}?`}
            line={`afkfleet draws items, hearts and food itself. It can show the game's own pictures instead${canLook ? ", from the Minecraft on this PC" : ""}.`}
          />
          <Compare />
          {canLook ? (
            <>
              <div className="flex flex-col gap-2">
                <Button data-name="look-here" onClick={() => setPhase("looking")}>
                  Look on this PC
                </Button>
                {no}
              </div>
              <WhereItLooks version={version} places={places} />
            </>
          ) : (
            <>
              <NowhereToLook />
              {elsewhere}
            </>
          )}
        </>
      ) : phase === "looking" || phase === "checking" ? (
        <>
          <StepHead
            key={phase}
            title={phase === "looking" ? "Looking on this PC…" : "Checking the file…"}
            line={`It has to be Minecraft ${version}, exactly as Mojang made it.`}
          />
          <Button
            data-name="cancel-waiting"
            variant="outline"
            onClick={() => setPhase(phase === "checking" ? ways : start)}
          >
            Cancel
          </Button>
        </>
      ) : phase === "missing" ? (
        <>
          <StepHead
            key="missing"
            title={`Minecraft ${version} isn't where afkfleet looks`}
            line="It may still be on this PC. The pictures can also come from Mojang, who makes the game."
          />
          {elsewhere}
        </>
      ) : phase === "loading" ? (
        <>
          <StepHead key="loading" title="Downloading from Mojang…" />
          <div data-name="download-progress" className="flex flex-col gap-1.5">
            <div
              role="progressbar"
              aria-label="Downloading"
              aria-valuemin={0}
              aria-valuemax={MEGABYTES}
              aria-valuenow={Math.round(loaded * MEGABYTES)}
              className="h-2 overflow-hidden rounded-full bg-muted"
            >
              <div
                className="h-full origin-left bg-primary motion-progress"
                style={{ scale: `${loaded} 1` }}
              />
            </div>
            <p className="font-mono text-note text-muted-foreground">
              {Math.round(loaded * MEGABYTES)} of {MEGABYTES} MB
            </p>
          </div>
          <Button data-name="cancel-waiting" variant="outline" onClick={() => setPhase(ways)}>
            Cancel
          </Button>
        </>
      ) : (
        <>
          <StepHead
            key="on"
            title={`Items look as in Minecraft ${isRenewed ? `${version} ` : ""}now`}
            line={`${
              pictures === null || pictures === "declined" ? "" : `${sourceWords(pictures)}. `
            }The pictures stay on this PC.`}
          />
          <Compare comes={wasAsked} />
          <div className="flex flex-col gap-2">
            <Button data-name="done" onClick={onClose}>
              {done}
            </Button>
            <Button
              data-name="keep-drawn"
              variant="outline"
              onClick={() => {
                set("declined");
                setPhase("ask");
              }}
            >
              Go back to the drawn ones
            </Button>
          </div>
        </>
      )}
    </Sheet>
  );
}

/** What it opens on this PC, said before it does: only the places that this PC has. */
const WhereItLooks = ({ version, places }: { version: string; places: readonly string[] }) => (
  <p data-name="where-it-looks" className="text-note text-muted-foreground">
    It looks for one file, Minecraft {version} itself, at its usual place in{" "}
    {places.join(" and in ")}. That's the only file it opens there, and the pictures never leave
    this PC.
  </p>
);

/** The same on a PC with neither of the two launchers it looks at. */
const NowhereToLook = () => (
  <p data-name="nowhere-to-look">
    They come from Minecraft's own file. afkfleet looks for it at the Minecraft Launcher and at
    Prism, and neither is on this PC: download it from Mojang, who makes the game, or choose the
    file. The pictures never leave this PC.
  </p>
);

/** The place for the one file they come from: empty while it's looked for, and then it's put there. */
function TheFile({ isFound, version }: { isFound: boolean; version: string }) {
  const file = useRef<HTMLSpanElement>(null);
  const wasFound = useRef(isFound);
  useLayoutEffect(() => {
    if (isFound && !wasFound.current && file.current !== null) {
      arrive(file.current, { what: "word" });
    }
    wasFound.current = isFound;
  }, [isFound]);
  return (
    <div
      data-name="the-file"
      className={cx(
        "h-13 rounded-lg border",
        isFound ? "border-transparent" : "border-dashed border-input",
      )}
    >
      {isFound ? (
        <span
          ref={file}
          data-motion="file-found"
          className="flex h-full items-center gap-3 surface-quiet px-3"
        >
          <FileIcon aria-hidden className="size-5 shrink-0 text-muted-foreground" />
          <span className="flex-1 font-semibold">Minecraft {version}</span>
          <CircleCheckIcon aria-hidden className="size-5 shrink-0 text-success" />
        </span>
      ) : null}
    </div>
  );
}

const SAMPLE = ["Sweet berries", "Bread", "Iron axe", "Diamond"].map((name) => made(name, 1));

/** The file stands before anything comes out of it, in ms. */
const OUT_OF_THE_FILE = 220;

/** The same few things in both pictures, beside each other. */
function Compare({ comes = false }: { comes?: boolean }) {
  const box = useRef<HTMLDivElement>(null);
  // Out of the file and into the app, one after the other.
  useLayoutEffect(() => {
    if (comes) {
      arriveInOrder(box.current?.querySelectorAll("[data-own] [data-item]") ?? [], {
        what: "item",
        wait: OUT_OF_THE_FILE,
      });
    }
  }, [comes]);
  return (
    <div ref={box} data-name="compare-pictures" className="flex flex-col gap-3 surface-quiet p-3">
      <Row title="Drawn by afkfleet" textured={false} />
      {HAS_TEXTURES ? (
        <Row title="The game's own" textured />
      ) : (
        <p data-name="no-pictures-here" className="rule-t pt-3 text-muted-foreground">
          <span className="font-semibold text-foreground">The game's own</span> would show here.
          They belong to Mojang, so this file of the prototype has none.
        </p>
      )}
    </div>
  );
}

function Row({ title, textured }: { title: string; textured: boolean }) {
  return (
    <PicturesContext value={textured}>
      <div data-own={textured ? "" : undefined} className="flex flex-col gap-1.5">
        <p className="text-note text-muted-foreground">{title}</p>
        <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
          <span className="flex gap-1">
            {SAMPLE.map((item) => (
              <span key={item.name} data-item="" className="inline-flex">
                <ItemSlot item={item} />
              </span>
            ))}
          </span>
          <span className="flex flex-col gap-1">
            <VitalRow kind="health" value={17} short nameless />
            <VitalRow kind="hunger" value={13} short nameless />
          </span>
        </div>
      </div>
    </PicturesContext>
  );
}
