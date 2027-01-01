// The live view without React: takes the agent's messages, lets the core make a picture of them in
// its own thread, and draws the bot's eyes and the map, each on a canvas in a place it's given. It
// draws only when something changed, at most once a frame, and ends with nothing left (ADR-0078).
import { type Host, openHost } from "./core/host";
import type { FromCore, Scene } from "./core/protocol";
import type { Graphics } from "./eyes/context";
import { closeGraphics, openGraphics } from "./eyes/context";
import type { Eyes, EyesInfo } from "./eyes/eyes";
import { HEARTBEAT } from "./form/caps";
import { Motion } from "./glide";
import { MapCanvas } from "./map/canvas";
import { type Palette, readPalette } from "./palette";
import { AT_FIRST, type Big, type LiveViewState } from "./state";

/** After three of the agent's signs of life didn't come, the picture may be old. */
export const SILENT_AFTER = 3 * HEARTBEAT;
/** A screen finer than this costs the eyes more than anyone sees. */
const FINEST = 2;
/** How finely the eyes are drawn and the map, in device pixels to a CSS pixel. */
const ratioNow = () => Math.min(FINEST, Math.max(1, globalThis.devicePixelRatio || 1));

const CALM = "(prefers-reduced-motion: reduce)";

/** Where the two canvases go. */
export interface Places {
  readonly eyes: HTMLElement;
  readonly map: HTMLElement;
}

/** What the view asks for, and whom it tells. */
export interface Around {
  /**
   * The pack of textures for these block states, in this order, or null for none. A rejection is
   * the same as none.
   */
  packFor(states: readonly string[]): Promise<Uint8Array | null>;
  /** The state changed. */
  onState(state: LiveViewState): void;
  /** Where the bot is, and who's near it. */
  onScene(scene: Scene | undefined): void;
  /** The person turned the eyes away from where the bot looks, or back. */
  onLook(away: boolean): void;
}

/** The parts a test replaces. */
export interface Means {
  readonly openHost: typeof openHost;
  readonly openGraphics: typeof openGraphics;
  /** Loads three.js and everything that needs it: a chunk of its own. */
  readonly loadEyes: () => Promise<{
    readonly Eyes: new (graphics: Graphics, told: (lost: boolean) => void) => Eyes;
  }>;
}

const MEANS: Means = { openHost, openGraphics, loadEyes: () => import("./eyes/eyes") };

type ForEyes = Extract<FromCore, { kind: "textures" | "sections" | "show" }>;

/** What the development page shows. */
export interface ViewInfo {
  readonly eyes: EyesInfo | undefined;
  /** Frames drawn since it was opened, and how long the last one's script took, in ms. */
  readonly frames: number;
  readonly took: number;
}

export class View {
  private readonly places: Places;
  private readonly around: Around;
  private readonly host: Host;
  private readonly motion = new Motion();
  private readonly map: MapCanvas;
  private eyes: Eyes | undefined;
  /** What the core made before the eyes were loaded, in its order. */
  private waiting: ForEyes[] | undefined;
  private state: LiveViewState = AT_FIRST;
  /** How the picture stands by the core's word. */
  private told: LiveViewState["picture"] = AT_FIRST.picture;
  private open = true;
  private frame: number | undefined;
  private silence: ReturnType<typeof setTimeout> | undefined;
  private lost = false;
  private covered = false;
  private stale = true;
  private frames = 0;
  private took = 0;
  private readonly endings: (() => void)[] = [];

  constructor(
    places: Places,
    around: Around,
    { marks, ...given }: Partial<Means> & { readonly marks?: number | undefined } = {},
  ) {
    const means = { ...MEANS, ...given };
    this.places = places;
    this.around = around;
    this.map = new MapCanvas(places.map);
    const graphics = means.openGraphics(places.eyes);
    this.host = means.openHost(
      (message) => this.hear(message),
      () => this.stop(),
    );
    this.host.send({ kind: "open", pictures: graphics?.pictures ?? 0, marks });
    this.watchThePage();
    if (graphics === undefined) {
      this.become({ eyes: "unavailable", big: "map" });
    } else {
      this.waiting = [];
      this.load(graphics, means).catch(() => {
        // Its file didn't load, or the card refused what it was given: the map goes on.
        this.waiting = undefined;
        const { eyes } = this;
        this.eyes = undefined;
        eyes?.close();
        closeGraphics(graphics);
        if (this.open) {
          this.become({ eyes: "unavailable", big: "map" });
        }
      });
    }
    this.drawSoon();
  }

  private async load(graphics: Graphics, means: Means): Promise<void> {
    const { Eyes } = await means.loadEyes();
    if (!this.open) {
      closeGraphics(graphics);
      return;
    }
    const eyes = new Eyes(graphics, (lost) => {
      this.lost = lost;
      this.become({ eyes: this.eyesNow() });
      this.drawSoon();
    });
    this.eyes = eyes;
    this.stale = true;
    for (const message of this.waiting ?? []) {
      eyes.take(message);
    }
    this.waiting = undefined;
    this.become({ eyes: this.eyesNow() });
    this.drawSoon();
  }

  /** How the eyes are, once they're loaded. */
  private eyesNow(): LiveViewState["eyes"] {
    return this.lost ? "lost" : this.covered ? "covered" : "shown";
  }

  /** Takes a message from the agent, inflated. */
  take(bytes: Uint8Array): void {
    if (!this.open || this.told.kind === "stopped") {
      return;
    }
    // A copy, since it's handed to the other thread: the caller's stays as it is.
    this.host.send({ kind: "message", bytes: bytes.slice() });
    this.listen();
  }

  /** Another pack may be there now, such as after the person gave the app another jar. */
  askAgain(): void {
    this.host.send({ kind: "ask_again" });
  }

  /** Makes the other picture the big one. Without the bot's eyes it's the map always. */
  show(big: Big): void {
    if (this.state.eyes !== "unavailable") {
      this.become({ big });
      this.drawSoon();
    }
  }

  /** Turns the eyes, in degrees: to the right and down. The bot doesn't turn. */
  look(right: number, down: number): void {
    const away = this.motion.looksAway;
    this.motion.look(right, down, performance.now());
    if (this.motion.looksAway !== away) {
      this.around.onLook(!away);
    }
    this.drawSoon();
  }

  /** Looks where the bot does again. */
  lookBack(): void {
    if (this.motion.looksAway) {
      this.motion.lookBack();
      this.around.onLook(false);
      this.drawSoon();
    }
  }

  info(): ViewInfo {
    return { eyes: this.eyes?.info(), frames: this.frames, took: this.took };
  }

  /** Ends it, and frees all it had. */
  close(): void {
    this.open = false;
    for (const end of this.endings) {
      end();
    }
    if (this.frame !== undefined) {
      cancelAnimationFrame(this.frame);
    }
    clearTimeout(this.silence);
    this.host.close();
    this.eyes?.close();
    this.eyes = undefined;
    this.waiting = undefined;
    this.map.close();
  }

  private hear(message: FromCore): void {
    if (!this.open) {
      return;
    }
    switch (message.kind) {
      case "standing":
        this.told = message.picture;
        this.become({ picture: message.picture, leftOut: message.leftOut });
        break;
      case "names":
        this.fetch(message.names);
        break;
      case "scene":
        this.motion.take(message.scene, performance.now());
        this.covered = message.scene.covered === "block";
        if (this.eyes !== undefined) {
          this.become({ eyes: this.eyesNow() });
        }
        this.around.onScene(message.scene);
        this.drawSoon();
        break;
      case "map":
        this.map.take(message.map);
        this.drawSoon();
        break;
      case "show":
        if (message.empty) {
          // Who and what was around is gone, until it's told who and what is now.
          this.motion.take(undefined, performance.now());
          this.map.take(undefined);
          this.around.onScene(undefined);
        }
        this.forEyes(message);
        break;
      case "textures":
        this.become({ textures: message.textures });
        this.forEyes(message);
        break;
      case "sections":
        this.forEyes(message);
        break;
    }
  }

  private forEyes(message: ForEyes): void {
    if (this.eyes !== undefined) {
      this.eyes.take(message);
      this.drawSoon();
    } else {
      this.waiting?.push(message);
    }
  }

  private fetch(states: readonly string[]): void {
    if (this.state.textures === "none") {
      this.become({ textures: "asked" });
    }
    const done = (bytes: Uint8Array | null) => {
      if (this.open) {
        this.host.send({ kind: "pack", bytes: bytes === null ? null : bytes.slice() });
      }
    };
    Promise.resolve(states)
      .then((names) => this.around.packFor(names))
      .then(done, () => done(null));
  }

  /** The core's thread broke off: what's shown stays, and the state says that it's over. */
  private stop(): void {
    if (this.open) {
      clearTimeout(this.silence);
      this.told = { kind: "stopped" };
      this.become({ picture: this.told });
    }
  }

  /** A message came: the next is due soon. */
  private listen(): void {
    clearTimeout(this.silence);
    if (this.state.picture.kind === "silent") {
      this.become({ picture: this.told });
    }
    this.silence = setTimeout(() => {
      const { kind } = this.told;
      if (kind === "current" || kind === "building" || kind === "renewing") {
        this.become({ picture: { kind: "silent" } });
      }
    }, SILENT_AFTER);
  }

  private become(change: Partial<LiveViewState>): void {
    const state = { ...this.state, ...change };
    if (
      Object.keys(change).some(
        (part) => !Object.is(Reflect.get(state, part), Reflect.get(this.state, part)),
      )
    ) {
      this.state = state;
      this.around.onState(state);
    }
  }

  /** What changes a picture without a message: its size, the theme, and the person's wishes. */
  private watchThePage(): void {
    const again = () => this.drawSoon();
    if (typeof ResizeObserver !== "undefined") {
      const sizes = new ResizeObserver(again);
      sizes.observe(this.places.eyes);
      sizes.observe(this.places.map);
      this.endings.push(() => sizes.disconnect());
    }
    // A window on another screen may be finer there, without another size.
    addEventListener("resize", again);
    this.endings.push(() => removeEventListener("resize", again));
    // The theme is a class of the root's (app/theme.ts).
    const theme = new MutationObserver(() => {
      this.stale = true;
      this.drawSoon();
    });
    theme.observe(document.documentElement, { attributeFilter: ["class"] });
    this.endings.push(() => theme.disconnect());
    if (typeof matchMedia === "function") {
      const calm = matchMedia(CALM);
      const heed = () => {
        this.motion.calm = calm.matches;
      };
      heed();
      calm.addEventListener("change", heed);
      this.endings.push(() => calm.removeEventListener("change", heed));
    }
  }

  private drawSoon(): void {
    if (this.open && this.frame === undefined) {
      this.frame = requestAnimationFrame(() => {
        this.frame = undefined;
        this.draw();
      });
    }
  }

  private draw(): void {
    const begun = performance.now();
    const ratio = ratioNow();
    if (this.stale || ratio !== this.painted) {
      this.stale = false;
      this.painted = ratio;
      this.paint(ratio);
    }
    const moment = this.motion.at(begun);
    const { eyes, map } = this.places;
    this.eyes?.draw(moment, eyes.clientWidth, eyes.clientHeight, ratio);
    this.map.draw(moment, map.clientWidth, map.clientHeight, ratio);
    this.frames += 1;
    this.took = performance.now() - begun;
    if (moment?.moving === true) {
      this.drawSoon();
    }
  }

  private painted = 0;

  /** Reads the app's colours and letters, as they are where the view stands. */
  private paint(ratio: number): void {
    const palette: Palette = readPalette(
      this.places.map,
      document.createElement("canvas").getContext("2d"),
    );
    const font = getComputedStyle(this.places.map).fontFamily || "sans-serif";
    this.map.paint(palette, font);
    this.eyes?.paint({ palette, font, ratio });
  }
}
