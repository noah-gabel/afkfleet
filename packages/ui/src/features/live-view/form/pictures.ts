// Which picture is shown while the next one comes: the old one stays until the new one is whole
// (Plan.md P18.9). It holds two at most, each within one picture's bounds.
import { WHOLE_WITHIN } from "./caps";
import { decode, type Packet } from "./message";
import { Viewer } from "./viewer";

/** How far the picture is. */
export type PictureStanding =
  /** None has begun: whoever holds the view asks for one. */
  | { readonly kind: "waiting" }
  /** One is being told for the first time, and what isn't there yet is drawn as missing. */
  | { readonly kind: "building" }
  /** It's what the agent told last. */
  | { readonly kind: "current" }
  /** A message was missed: what's shown is old, and whoever holds the view asks for a picture. */
  | { readonly kind: "behind" }
  /** What's shown is old, and the next picture is on its way. */
  | { readonly kind: "renewing" }
  /** The agent tells another release's form, which this app can't read. */
  | { readonly kind: "other_version"; readonly version: number };

export class Pictures {
  private readonly marks: number | undefined;
  private viewer: Viewer;
  private coming: { readonly viewer: Viewer; readonly begun: number } | undefined;
  /** The next picture missed a message: the old one stays, and another one is needed. */
  private lost = false;
  private otherVersion: number | undefined;
  private turns = 0;
  private atOnce = true;

  /** `marks` is how many codes are marks, for the golden test. */
  constructor(marks?: number) {
    this.marks = marks;
    this.viewer = new Viewer(marks);
  }

  /** The picture that's shown. Behind, it's the last thing known. */
  get shown(): Viewer {
    return this.viewer;
  }

  /** Counts up whenever the shown picture is another one, or another world. */
  get turn(): number {
    return this.turns;
  }

  /**
   * Whether the last turn left nothing of the picture before it standing: then the new one is shown
   * as it comes. Otherwise the old one stays until the new one is drawn.
   */
  get turnedAtOnce(): boolean {
    return this.atOnce;
  }

  get standing(): PictureStanding {
    if (this.otherVersion !== undefined) {
      return { kind: "other_version", version: this.otherVersion };
    }
    if (this.coming !== undefined) {
      return { kind: "renewing" };
    }
    if (this.viewer.standing === "waiting") {
      return { kind: "waiting" };
    }
    if (this.lost || this.viewer.standing === "behind") {
      return { kind: "behind" };
    }
    return { kind: this.viewer.whole ? "current" : "building" };
  }

  /** Takes a message's inflated bytes at `now`, in ms of any clock that only goes on. */
  take(bytes: Uint8Array, now: number): void {
    if (this.coming !== undefined && now - this.coming.begun >= WHOLE_WITHIN) {
      // It may never be whole: its server changes it all the time, or the bot flies on.
      this.turnTo(this.coming.viewer, false);
    }
    const read = decode(bytes);
    if (read.ok) {
      this.follow(read.value, now);
      return;
    }
    if (read.error.kind === "other_version") {
      this.otherVersion = read.error.version;
    }
    this.miss();
  }

  private follow(packet: Packet, now: number): void {
    if (packet.message.kind === "begin") {
      this.begin(packet, now);
      return;
    }
    if (this.lost) {
      return;
    }
    const target = this.coming?.viewer ?? this.viewer;
    if (target.apply(packet) !== undefined || target.standing === "behind") {
      this.miss();
      return;
    }
    if (target.standing === "waiting") {
      return;
    }
    const entered = packet.message.kind === "enter";
    if (this.coming !== undefined) {
      if (target.whole || entered) {
        this.turnTo(target, entered);
      }
    } else if (entered) {
      this.turnTo(target, true);
    }
  }

  private begin(packet: Packet, now: number): void {
    this.otherVersion = undefined;
    this.lost = false;
    const viewer = new Viewer(this.marks);
    viewer.apply(packet);
    if (this.viewer.hasChunks) {
      this.coming = { viewer, begun: now };
    } else {
      this.turnTo(viewer, true);
    }
  }

  /** Nobody tells it anything from now on: what it has is old until another picture begins. */
  leave(): void {
    this.miss();
  }

  /** A message of the picture that's being told was lost, unreadable or didn't fit. */
  private miss(): void {
    this.viewer.fallBehind();
    if (this.coming !== undefined) {
      this.coming = undefined;
      this.lost = true;
    }
  }

  private turnTo(viewer: Viewer, atOnce: boolean): void {
    this.viewer = viewer;
    this.coming = undefined;
    this.turns += 1;
    this.atOnce = atOnce;
  }
}
