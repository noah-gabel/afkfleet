// Whether a PC draws the view slowly: then it draws fewer pictures a second and less far, instead
// of holding up the rest of the app (the design track's D7). It's found out once for a view.

/** So long after a picture the page is ready for the next one on a PC that's slow, in ms. */
const SLOW = 50;
/** How many pictures it takes to say so, more than half of them slow. */
const PICTURES = 24;
/** The time between two pictures on a slow PC, in ms: ten a second. */
export const SLOW_EVERY = 100;

export class Pace {
  private readonly times: number[] = [];
  private isSlow = false;

  get slow(): boolean {
    return this.isSlow;
  }

  /** How long the page took from one picture to the next moment it could draw. */
  add(ms: number): void {
    this.times.push(ms);
    if (this.times.length > PICTURES) {
      this.times.shift();
    }
    const slow = this.times.filter((one) => one > SLOW).length;
    this.isSlow ||= this.times.length === PICTURES && slow > PICTURES / 2;
  }
}
