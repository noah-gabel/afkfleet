// The live view's own thread, without the thread: takes the agent's messages and a pack, and makes
// faces, the map and the scene from them, a slice at a time. It runs in a worker, and where there's
// none in the page itself, between two of the page's own tasks (ADR-0078).
import type { Area, Entity } from "../form/message";
import { type PictureStanding, Pictures } from "../form/pictures";
import { hasChunk, hasHeight, type SectionPos, sectionKey } from "../form/viewer";
import { type Onto, raster, type Standing } from "../map/raster";
import { isFull, type Look, Looks, NOTHING } from "../mesh/looks";
import { Mesher, type World } from "../mesh/mesher";
import { Pack } from "../pack/pack";
import type { FromCore, MadeSection, Scene, SceneEntity, Textures, ToCore } from "./protocol";

/**
 * The most faces of a whole picture: 64 MB, ten times a village's. A server can build a world in
 * which every side shows; what's farthest from the bot is then shown as not known, and counted.
 */
export const MAX_QUADS = 2 ** 20;
/** Below this part of it, what was too many is tried again. */
const ROOM_AGAIN = 0.9;
/** How long a map may be old while sections wait, in ms. */
const MAP_EVERY = 300;
/** How many blocks above an entity's feet are looked at: as many as the agent asks for. */
const MOST_ABOVE = 3;
/** How far over its feet a player's eyes are, in blocks, by how tall it is at least. */
const EYES: readonly (readonly [number, number])[] = [
  [1.7, 1.62],
  [1, 1.27],
  [0, 0.4],
];
/** Entities are told in 1/64 of a block and 1/256 of a turn. */
const SPOT_PARTS = 64;
const TURN = 360 / 256;

/** What a core needs of its thread. */
export interface Surroundings {
  /** Milliseconds of a clock that only goes on. */
  now(): number;
  send(message: FromCore, transfer: Transferable[]): void;
}

interface Built {
  readonly at: SectionPos;
  readonly quads: number;
  /** The highest code it was made with, its neighbours' too. */
  readonly highest: number;
}

/** What a turn of work changes on the page: a section is in one of the two at most. */
class Slice {
  readonly made = new Map<string, MadeSection>();
  readonly gone = new Set<string>();

  make(section: MadeSection): void {
    this.made.set(section.key, section);
    this.gone.delete(section.key);
  }

  drop(key: string): void {
    this.made.delete(key);
    this.gone.add(key);
  }
}

/** A question for a pack: for how many names of which list. Its answer is for no other. */
interface Question {
  readonly list: number;
  readonly names: number;
  /** It waits for its answer. */
  readonly open: boolean;
  /** Another pack may be there since it was asked, so its answer counts for nothing. */
  readonly old: boolean;
}

export class Core {
  private readonly to: Surroundings;
  private readonly pictures = new Pictures();
  private readonly looks = new Looks();
  private readonly mesher: Mesher;
  private readonly world: World;
  private readonly most: number;
  /** How many pictures the graphics card takes. With none there's the map alone. */
  private readonly takes: number;
  /** The picture's number towards the page, and the one of `pictures` it shows. */
  private turn = 0;
  private shownTurn = 0;
  /** The picture waits until all of it is made; the page shows the one before it. */
  private waits = false;
  private readonly queue = new Map<string, SectionPos>();
  private readonly built = new Map<string, Built>();
  private readonly tooMany = new Map<string, SectionPos>();
  /** The sections of this picture that the page has. */
  private readonly sent = new Set<string>();
  private quads = 0;
  /** The section the bot was in when the left-out ones were last looked at. */
  private botIn: string | undefined;
  /** The newest question. There's one at a time. */
  private question: Question | undefined;
  private textures: Extract<FromCore, { kind: "textures" }> | undefined;
  private mapIsOld = false;
  private mapMade = Number.NEGATIVE_INFINITY;
  private map: Onto | undefined;
  private reach: Area["radius"] = 2;
  private sceneIsOld = false;
  private moves = 0;
  private bot: unknown;
  private said = "";

  constructor(
    to: Surroundings,
    { pictures }: { readonly pictures: number },
    most: number = MAX_QUADS,
  ) {
    this.to = to;
    this.most = most;
    this.takes = pictures;
    this.mesher = new Mesher(this.looks, pictures);
    this.world = {
      around: (at) => {
        const { area } = this;
        if (area === undefined || !hasChunk(area, at) || !hasHeight(area, at.y)) {
          return "outside";
        }
        return this.tooMany.has(sectionKey(at))
          ? "missing"
          : (this.pictures.shown.section(at) ?? "missing");
      },
    };
    this.say();
  }

  handle(message: Exclude<ToCore, { kind: "open" }>): void {
    switch (message.kind) {
      case "message":
        this.take(message.bytes);
        break;
      case "pack":
        this.dress(message.bytes);
        break;
      case "ask_again":
        this.question = this.question?.open === true ? { ...this.question, old: true } : undefined;
        this.ask();
        break;
      case "reach":
        this.reachTo(message.chunks);
        break;
      case "left":
        this.pictures.leave();
        break;
    }
    this.say();
  }

  private take(bytes: Uint8Array): void {
    this.pictures.take(bytes, this.to.now());
    const viewer = this.pictures.shown;
    if (this.pictures.turn !== this.shownTurn) {
      this.shownTurn = this.pictures.turn;
      this.looks.start(viewer.names);
      this.begin(!this.pictures.turnedAtOnce);
    }
    this.looks.grow();
    this.queueTouched();
    if (this.sceneIsOld && this.quads < this.most * ROOM_AGAIN) {
      // Only when the agent told something, never because of what was made here: a section that
      // comes and its neighbours that grow could otherwise push each other out for ever.
      for (const [key, at] of this.tooMany) {
        this.queue.set(key, at);
      }
    }
    if (viewer.bot !== this.bot) {
      this.bot = viewer.bot;
      this.moves += 1;
      this.sceneIsOld = true;
      this.tryNearer();
      const standing = this.standing();
      this.mapIsOld ||= standing !== undefined && this.map?.isFor(standing) !== true;
    }
    this.ask();
  }

  /** What was left out is tried again once the bot is nearer to it than to what's shown. */
  private tryNearer(): void {
    const { bot } = this.pictures.shown;
    const isIn = bot && [bot.x, bot.y, bot.z].map((one) => Math.floor(one / 16)).join();
    if (this.tooMany.size === 0 || isIn === this.botIn) {
      return;
    }
    this.botIn = isIn;
    const far = this.farness();
    let farthest = 0;
    for (const { at, quads } of this.built.values()) {
      farthest = quads > 0 ? Math.max(farthest, far(at)) : farthest;
    }
    for (const [left, at] of this.tooMany) {
      if (far(at) < farthest) {
        this.queue.set(left, at);
      }
    }
  }

  /** What's drawn: the agent's area, or less of it on a PC that draws slowly. */
  private get area(): Area | undefined {
    const { area } = this.pictures.shown;
    return area && { ...area, radius: this.reach === 1 ? 1 : area.radius };
  }

  /** Everything past the reach goes, and what's at the new edge borders on nothing known. */
  private reachTo(chunks: Area["radius"]): void {
    this.reach = chunks;
    this.pictures.shown.touchEverything();
    this.queueTouched();
  }

  private queueTouched(): void {
    for (const at of this.pictures.shown.takeTouched()) {
      this.queue.set(sectionKey(at), at);
      this.mapIsOld = true;
      this.sceneIsOld = true;
    }
  }

  /** The blocks the bot's feet and its head are in. */
  private standing(): Standing | undefined {
    const { bot } = this.pictures.shown;
    return (
      bot && {
        x: Math.floor(bot.x),
        z: Math.floor(bot.z),
        feet: Math.floor(bot.y),
        head: Math.floor(bot.y + this.eyes()),
      }
    );
  }

  /** Another picture: it's shown as it's made, or waits until all of it is. */
  private begin(waits: boolean): void {
    this.turn += 1;
    this.queue.clear();
    this.built.clear();
    this.tooMany.clear();
    this.sent.clear();
    this.quads = 0;
    this.waits = waits;
    // The last one's map says nothing of who's where in this one.
    this.map = undefined;
    this.mapMade = Number.NEGATIVE_INFINITY;
    this.mapIsOld = true;
    this.sceneIsOld = true;
    if (!waits) {
      this.show(true);
    }
  }

  private show(empty: boolean): void {
    this.waits = false;
    if (this.textures !== undefined) {
      this.to.send(this.textures, [this.textures.pixels.buffer]);
      this.textures = undefined;
    }
    this.to.send({ kind: "show", turn: this.turn, empty }, []);
  }

  /** Asks for a pack for all names so far, once at a time. */
  private ask(): void {
    const { texts, list } = this.looks;
    const { question } = this;
    const asked = question?.list === list ? question.names : 0;
    if (question?.open !== true && texts.length !== asked) {
      this.question = { list, names: texts.length, open: true, old: false };
      this.to.send({ kind: "names", names: [...texts] }, []);
    }
  }

  private dress(bytes: Uint8Array | null): void {
    const { question } = this;
    if (question === undefined || question.old || question.list !== this.looks.list) {
      // The answer to another question: its states' numbers, or its jar, aren't the ones of now.
      this.question = undefined;
      this.ask();
      return;
    }
    this.question = { ...question, open: false };
    const pack = bytes === null ? undefined : Pack.read(bytes, question.names);
    const before = this.looks.pack;
    if (pack !== undefined || before !== undefined) {
      const lowest = this.looks.dress(pack);
      if (before !== undefined && (pack === undefined || !pack.continues(before))) {
        // Another jar: no number of the old pack means the same in this one. What's shown stays
        // as it is until all of it was made anew.
        const all = [...this.built.values()].map(({ at }) => at);
        const waiting = [...this.queue];
        this.begin(true);
        for (const at of [...all, ...waiting.map(([, one]) => one)]) {
          this.queue.set(sectionKey(at), at);
        }
      } else {
        for (const [key, { at, highest }] of this.built) {
          if (highest >= lowest) {
            this.queue.set(key, at);
          }
        }
      }
      this.mapIsOld = true;
      // What one sees through is only known from the pack, and the bot may stand in it.
      this.sceneIsOld = true;
    }
    this.tell(pack === undefined ? (bytes === null ? "none" : "refused") : "shown", pack);
    this.ask();
  }

  private tell(textures: Textures, pack: Pack | undefined): void {
    // Faces with a later picture are drawn flat (`Mesher`), and a card refuses them all for one
    // that's too many.
    const count = Math.min(pack?.pictures ?? 0, this.takes);
    const pixels = pack?.pixels(count) ?? new Uint8Array(0);
    const message = { kind: "textures", textures, pixels, count } as const;
    if (this.waits) {
      this.textures = message;
    } else {
      this.to.send(message, [pixels.buffer]);
    }
  }

  /** Works until `until`, and answers whether something is left to do. */
  work(until: number): boolean {
    const slice = new Slice();
    if (this.takes === 0) {
      this.queue.clear();
    }
    while (this.queue.size > 0) {
      const [key, at] = this.nearest();
      this.queue.delete(key);
      this.make(key, at, slice);
      if (this.to.now() >= until) {
        break;
      }
    }
    this.tellSections(slice);
    const done = this.queue.size === 0;
    if (done && this.waits) {
      this.show(false);
    }
    if (!this.waits) {
      this.tellMap(done);
      this.tellScene();
    }
    this.say();
    return !done;
  }

  private tellSections({ made, gone }: Slice): void {
    const lost = [...gone].filter((key) => this.sent.delete(key));
    if (made.size > 0 || lost.length > 0) {
      const sections = [...made.values()];
      for (const key of made.keys()) {
        this.sent.add(key);
      }
      const buffers = sections.flatMap(({ solid, blended }) => [solid.buffer, blended.buffer]);
      this.to.send({ kind: "sections", turn: this.turn, made: sections, gone: lost }, buffers);
    }
  }

  /** What says how far a section is from the bot: a number that only grows with it. */
  private farness(): (at: SectionPos) => number {
    const { bot, area } = this.pictures.shown;
    const x = bot === undefined ? (area?.center.x ?? 0) : bot.x / 16 - 0.5;
    const z = bot === undefined ? (area?.center.z ?? 0) : bot.z / 16 - 0.5;
    const y = bot === undefined ? 4 : bot.y / 16 - 0.5;
    return (at) => (at.x - x) ** 2 + (at.y - y) ** 2 + (at.z - z) ** 2;
  }

  /** The waiting section that's nearest to the bot. */
  private nearest(): [string, SectionPos] {
    const farness = this.farness();
    let best: [string, SectionPos] | undefined;
    let least = Number.POSITIVE_INFINITY;
    for (const entry of this.queue) {
      const far = farness(entry[1]);
      if (far < least) {
        least = far;
        best = entry;
      }
    }
    return best ?? ["", { x: 0, y: 0, z: 0 }];
  }

  /**
   * Whose faces go so that `quads` more have room at `at`: the farthest ones, and nobody who's as
   * near. Nothing if all of them together wouldn't be enough.
   */
  private goneFor(at: SectionPos, quads: number): readonly [string, Built][] | undefined {
    let over = this.quads + quads - this.most;
    if (over <= 0) {
      return [];
    }
    const farness = this.farness();
    const own = farness(at);
    const going: [string, Built][] = [];
    const farther = [...this.built]
      .filter(([, one]) => one.quads > 0 && farness(one.at) > own)
      .sort(([, one], [, other]) => farness(other.at) - farness(one.at));
    for (const entry of farther) {
      going.push(entry);
      over -= entry[1].quads;
      if (over <= 0) {
        return going;
      }
    }
    return undefined;
  }

  private make(key: string, at: SectionPos, slice: Slice): void {
    const before = this.built.get(key);
    const wasTooMuch = this.tooMany.delete(key);
    const meshed = this.mesher.mesh(this.world, at);
    this.quads -= before?.quads ?? 0;
    if (meshed === undefined) {
      this.built.delete(key);
      slice.drop(key);
      return;
    }
    const going = this.goneFor(at, meshed.quads);
    const fits = going !== undefined;
    const quads = fits ? meshed.quads : 0;
    this.quads += quads;
    this.built.set(key, { at, quads, highest: meshed.highest });
    if (!fits) {
      this.tooMany.set(key, at);
    }
    if (fits === wasTooMuch) {
      // What's beside it borders on something that isn't known from now on, or no longer.
      this.queueBeside(at);
    }
    if (quads > 0) {
      slice.make({ key, ...at, solid: meshed.solid, blended: meshed.blended });
    } else {
      slice.drop(key);
    }
    for (const [farKey, far] of going ?? []) {
      // It comes back only when the agent told something: see `take`.
      this.queue.delete(farKey);
      this.quads -= far.quads;
      this.built.set(farKey, { ...far, quads: 0 });
      this.tooMany.set(farKey, far.at);
      slice.drop(farKey);
      this.queueBeside(far.at);
    }
  }

  private queueBeside({ x, y, z }: SectionPos): void {
    for (const at of [
      { x, y: y - 1, z },
      { x, y: y + 1, z },
      { x, y, z: z - 1 },
      { x, y, z: z + 1 },
      { x: x - 1, y, z },
      { x: x + 1, y, z },
    ]) {
      const key = sectionKey(at);
      if (this.built.has(key) && !this.tooMany.has(key)) {
        this.queue.set(key, at);
      }
    }
  }

  private tellMap(done: boolean): void {
    const { area } = this;
    const { dimension } = this.pictures.shown;
    const bot = this.standing();
    const now = this.to.now();
    if (
      !this.mapIsOld ||
      area === undefined ||
      dimension === undefined ||
      bot === undefined ||
      (!done && now - this.mapMade < MAP_EVERY)
    ) {
      return;
    }
    const viewer = this.pictures.shown;
    const sections = (at: SectionPos) => viewer.section(at);
    const toTheSky = area.lowest + area.sections >= dimension.lowest + dimension.sections;
    this.map = raster({ sections, looks: this.looks, area, toTheSky, bot });
    const { map } = this.map;
    this.mapIsOld = false;
    this.mapMade = now;
    // Who's on it may have changed with it.
    this.sceneIsOld = true;
    this.to.send({ kind: "map", map }, [map.spots.buffer, map.pixels.buffer, map.heights.buffer]);
  }

  private tellScene(): void {
    const viewer = this.pictures.shown;
    const { bot, dimension } = viewer;
    const { area } = this;
    if (!this.sceneIsOld || area === undefined || bot === undefined || dimension === undefined) {
      return;
    }
    this.sceneIsOld = false;
    const entities = [...viewer.entities.values()]
      .filter((entity) => entity.id !== bot.id && this.isSeen(entity))
      .map((entity): SceneEntity => {
        const { id, name, spot } = entity;
        const [x, y, z] = [spot.x / SPOT_PARTS, spot.y / SPOT_PARTS, spot.z / SPOT_PARTS];
        const [width, height] = [entity.width / SPOT_PARTS, entity.height / SPOT_PARTS];
        const open = this.map?.openAt(x, y, z, height);
        const kind = viewer.name(entity.kind)?.text ?? "";
        return { id, kind, name, x, y, z, width, height, yaw: spot.head * TURN, open };
      });
    const { jumped } = viewer;
    const eyes = this.eyes();
    const around = this.lookAt(bot.x, bot.y + eyes, bot.z);
    const blocked = around.kind === "hidden" || isFull(around);
    const covered = around.kind === "missing" ? "unknown" : blocked ? "block" : undefined;
    const { moves } = this;
    const world = dimension.name;
    const scene: Scene = { moves, world, area, bot, eyes, covered, jumped, entities };
    this.to.send({ kind: "scene", scene }, []);
  }

  /** How far over its feet the bot's eyes are. The agent lists the bot among the entities too. */
  private eyes(): number {
    const { bot, entities } = this.pictures.shown;
    const own = bot && entities.get(bot.id);
    const tall = own === undefined || own.height === 0 ? 1.8 : own.height / SPOT_PARTS;
    return EYES.find(([least]) => tall >= least)?.[1] ?? 1.62;
  }

  /** What's drawn at a place, in blocks. Over the highest and under the lowest there's nothing. */
  private lookAt(x: number, y: number, z: number): Look {
    const viewer = this.pictures.shown;
    const { area } = viewer;
    const [bx, by, bz] = [Math.floor(x), Math.floor(y), Math.floor(z)];
    const column = area && viewer.section({ x: bx >> 4, y: area.lowest, z: bz >> 4 });
    return area !== undefined && column !== undefined && !hasHeight(area, by >> 4)
      ? NOTHING
      : this.looks.of(viewer.code(bx, by, bz));
  }

  /**
   * Whether an entity is where anyone could see it: some of it, from its feet on, is in a place
   * that was told. An agent leaves the others out by the same heights (ADR-0076, F10); this holds
   * whatever it tells.
   */
  private isSeen({ spot, height }: Entity): boolean {
    const feet = Math.floor(spot.y / SPOT_PARTS);
    const top = Math.floor((spot.y + Math.max(height, 1) - 1) / SPOT_PARTS);
    for (let y = feet; y <= Math.min(top, feet + MOST_ABOVE); y += 1) {
      const look = this.lookAt(spot.x / SPOT_PARTS, y, spot.z / SPOT_PARTS);
      if (look.kind === "nothing" || look.kind === "block") {
        return true;
      }
    }
    return false;
  }

  /** Says how the picture stands, if that changed. */
  private say(): void {
    const stands = this.pictures.standing;
    const made = stands.kind === "current" || stands.kind === "building";
    const picture: PictureStanding = made && this.waits ? { kind: "renewing" } : stands;
    const leftOut = { ...this.pictures.shown.leftOut, sections: this.tooMany.size };
    const said = JSON.stringify([picture, leftOut]);
    if (said !== this.said) {
      this.said = said;
      this.to.send({ kind: "standing", picture, leftOut }, []);
    }
  }
}
