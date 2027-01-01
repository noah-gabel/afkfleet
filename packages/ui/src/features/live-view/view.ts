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
import { MapCanvas, type Spot } from "./map/canvas";
import { Pace, SLOW_EVERY } from "./pace";
import { type Palette, readPalette } from "./palette";
import { CLOCK, type Clock, type Rest, Watching } from "./rest";
import { AT_FIRST, type Big, isWatched, type LiveViewState } from "./state";

/** So long after the last message the picture may be old: the agent's next sign of life is late. */
export const SILENT_AFTER = 1.5 * HEARTBEAT;
/** A screen finer than this costs the eyes more than anyone sees. */
const FINEST = 2;
/** How finely the eyes are drawn and the map, in device pixels to a CSS pixel. */
const ratioNow = () => Math.min(FINEST, Math.max(1, globalThis.devicePixelRatio || 1));

const CALM = "(prefers-reduced-motion: reduce)";

const SILENT: LiveViewState["picture"] = { kind: "silent" };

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
  /** The person turned or moved the large picture away from the bot, or back. */
  onAway(away: boolean): void;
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

/** How a view begins. */
export interface Beginning {
  /** The large picture, where this PC can draw both. */
  readonly big: Big;
  /** What tells how long nobody touched the app. */
  readonly clock?: Clock | undefined;
  /** Whether this PC is slow, where that isn't to be found out. */
  readonly slow?: boolean | undefined;
  /** How many codes are marks, for the golden files. */
  readonly marks?: number | undefined;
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
  private state: LiveViewState;
  /** How the picture stands by the core's word. */
  private told: LiveViewState["picture"] = AT_FIRST.picture;
  private open = true;
  private frame: number | undefined;
  /** What a slow PC waits for before its next picture. */
  private wait: ReturnType<typeof setTimeout> | undefined;
  /** There's something new to draw. */
  private due = false;
  /** When the last picture was done, until the page is ready for another one. */
  private drawnAt: number | undefined;
  private readonly pace: Pace | undefined;
  private readonly watching: Watching;
  private window: boolean | undefined;
  private silence: ReturnType<typeof setTimeout> | undefined;
  /** The agent's next word is late. Only the agent ends that, never what the core makes. */
  private silent = false;
  private lost = false;
  private covered = false;
  private away = false;
  private stale = true;
  private frames = 0;
  private took = 0;
  private readonly endings: (() => void)[] = [];

  constructor(
    places: Places,
    around: Around,
    { big, clock = CLOCK, slow, marks }: Beginning,
    given: Partial<Means> = {},
  ) {
    const means = { ...MEANS, ...given };
    this.places = places;
    this.around = around;
    this.state = { ...AT_FIRST, big };
    this.pace = slow === undefined ? new Pace() : undefined;
    this.map = new MapCanvas(places.map);
    this.map.large = big === "map";
    this.watching = new Watching(clock, (rest) => this.restNow(rest));
    const graphics = means.openGraphics(places.eyes);
    this.host = means.openHost(
      (message) => this.hear(message),
      () => this.stop(),
    );
    this.host.send({ kind: "open", pictures: graphics?.pictures ?? 0, marks });
    this.watchThePage();
    around.onState(this.state);
    if (slow === true) {
      this.slowDown();
    }
    if (graphics === undefined) {
      this.goWithoutEyes();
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
          this.goWithoutEyes();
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

  /** This PC has the map alone. The person's choice stays what it is for one that has both. */
  private goWithoutEyes(): void {
    this.become({ eyes: "unavailable", big: "map" });
    this.home();
  }

  /** How the eyes are, once they're loaded. */
  private eyesNow(): LiveViewState["eyes"] {
    return this.lost ? "lost" : this.covered ? "covered" : "shown";
  }

  /** Takes a message from the agent, inflated. */
  take(bytes: Uint8Array): void {
    if (!this.open || !isWatched(this.state) || this.told.kind === "stopped") {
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

  /** Marks where the bot's job is done, or nothing. */
  mark(spot: Spot | undefined): void {
    this.map.spot = spot;
    this.drawSoon();
  }

  /**
   * Makes the other picture the large one. Without the bot's eyes it's the map always. The one that
   * gets small goes back to the bot, since nobody can move it there.
   */
  show(big: Big): void {
    if (this.state.eyes !== "unavailable") {
      this.become({ big });
      this.home();
    }
  }

  /** Turns the eyes, in degrees: to the right and down. The bot doesn't turn. */
  look(right: number, down: number): void {
    this.motion.look(right, down, performance.now());
    this.moved();
  }

  /** Moves the map under the hand, in CSS pixels. */
  pan(right: number, down: number): void {
    this.map.move(right, down);
    this.moved();
  }

  /** Looks closer at the map, or from farther away. */
  zoom(times: number): void {
    this.map.zoom(times);
    this.moved();
  }

  /** Looks where the bot does again, and goes with it. */
  home(): void {
    this.motion.lookBack();
    this.map.home();
    this.moved();
  }

  private moved(): void {
    const away = this.state.big === "eyes" ? this.motion.looksAway : this.map.moved;
    if (away !== this.away) {
      this.away = away;
      this.around.onAway(away);
    }
    this.drawSoon();
  }

  /**
   * Whether the window is minimised or hidden, by its holder's word, or nothing for the page's own.
   * The page may take a window that another one covers for hidden, and that one goes on.
   */
  minimised(minimised: boolean | undefined): void {
    this.window = minimised;
    this.lookForWindow();
  }

  private lookForWindow(): void {
    this.watching.hidden(this.window ?? document.hidden);
  }

  /** The person watches on, after the view asked or ended. */
  goOn(): void {
    this.watching.goOn();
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
    this.watching.close();
    this.dontDraw();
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
        this.become({ picture: this.pictureNow(), leftOut: message.leftOut });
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
    this.silent = false;
    this.become({ picture: this.pictureNow() });
    this.silence = setTimeout(() => {
      this.silent = true;
      this.become({ picture: this.pictureNow() });
    }, SILENT_AFTER);
  }

  /** How the picture stands by the core's word, unless the agent's silence says more. */
  private pictureNow(): LiveViewState["picture"] {
    const { kind } = this.told;
    const fresh = kind === "current" || kind === "building" || kind === "renewing";
    return this.silent && fresh ? SILENT : this.told;
  }

  private become(change: Partial<LiveViewState>): void {
    const state = { ...this.state, ...change };
    if (
      Object.keys(change).some(
        (part) => !Object.is(Reflect.get(state, part), Reflect.get(this.state, part)),
      )
    ) {
      this.state = state;
      this.map.large = state.big === "map";
      this.around.onState(state);
    }
  }

  /** What changes a picture without a message: its size, the theme, and the person's wishes. */
  private watchThePage(): void {
    const heard = (on: Window | Document, kind: string, hear: (event: Event) => void) => {
      on.addEventListener(kind, hear, { capture: true, passive: true });
      this.endings.push(() => on.removeEventListener(kind, hear, { capture: true }));
    };
    heard(document, "visibilitychange", () => this.lookForWindow());
    this.lookForWindow();
    for (const kind of ["pointerdown", "pointermove", "keydown", "wheel"] as const) {
      heard(window, kind, (event) => {
        // A page that changes under a pointer that lies still tells of it as well.
        const still = event instanceof MouseEvent && event.movementX === 0 && event.movementY === 0;
        if (kind !== "pointermove" || !still) {
          this.watching.touch();
        }
      });
    }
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

  /** Nobody watches any more, or somebody does again. */
  private restNow(rest: Rest): void {
    const watched = isWatched(this.state);
    this.become({ rest });
    if (isWatched(this.state) === watched) {
      return;
    }
    if (watched) {
      // What's held is old from now on, so that whoever comes back asks for another picture.
      clearTimeout(this.silence);
      this.dontDraw();
      this.host.send({ kind: "left" });
    } else {
      this.drawSoon();
    }
  }

  /** Fewer pictures a second, and less far. That's for as long as the view is open. */
  private slowDown(): void {
    this.become({ slow: true });
    this.host.send({ kind: "reach", chunks: 1 });
  }

  private drawSoon(): void {
    this.due = true;
    this.nextFrame();
  }

  private nextFrame(): void {
    if (
      !this.open ||
      !isWatched(this.state) ||
      this.frame !== undefined ||
      this.wait !== undefined
    ) {
      return;
    }
    const wait = this.state.slow && this.drawnAt !== undefined ? this.drawnAt + SLOW_EVERY : 0;
    const now = performance.now();
    if (now < wait) {
      this.wait = setTimeout(() => {
        this.wait = undefined;
        this.nextFrame();
      }, wait - now);
      return;
    }
    this.frame = requestAnimationFrame(() => {
      this.frame = undefined;
      this.timed();
      if (this.due) {
        this.due = false;
        this.draw();
      }
    });
  }

  private dontDraw(): void {
    if (this.frame !== undefined) {
      cancelAnimationFrame(this.frame);
      this.frame = undefined;
    }
    clearTimeout(this.wait);
    this.wait = undefined;
    this.drawnAt = undefined;
  }

  /** How long the page took from the last picture until it could draw again. */
  private timed(): void {
    if (this.pace !== undefined && !this.state.slow && this.drawnAt !== undefined) {
      // A window out of sight gets no frames, which says nothing of the PC.
      if (!document.hidden) {
        this.pace.add(performance.now() - this.drawnAt);
      }
      this.drawnAt = undefined;
      if (this.pace.slow) {
        this.slowDown();
      }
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
    this.drawnAt = performance.now();
    this.took = this.drawnAt - begun;
    if (moment?.moving === true) {
      this.drawSoon();
    } else if (this.pace !== undefined && !this.state.slow) {
      // Nothing is drawn then: it only says when the page is ready again.
      this.nextFrame();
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
