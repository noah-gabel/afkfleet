// The bot's eyes, drawn with three.js (ADR-0078). Only this folder knows it, and it's loaded when a
// view is opened. It draws when it's told to, never by itself.
//
// **The graphics card counts from a corner near the bot, never from the world's middle:** its
// numbers have 32 bits, and near the world's border those know only every second block. Sections
// stand where they do in the world, in a group that's moved back by that corner; everything else
// gets its place from there before it's handed on.
import {
  BoxGeometry,
  BufferAttribute,
  BufferGeometry,
  DataArrayTexture,
  DynamicDrawUsage,
  GLSL3,
  Group,
  InstancedBufferAttribute,
  InstancedMesh,
  InterleavedBuffer,
  InterleavedBufferAttribute,
  IntType,
  Matrix4,
  Mesh,
  NearestFilter,
  NearestMipmapLinearFilter,
  NoColorSpace,
  PerspectiveCamera,
  Quaternion,
  RepeatWrapping,
  RGBAFormat,
  Scene,
  ShaderMaterial,
  Sphere,
  Vector3,
  WebGLRenderer,
} from "three";

import type { FromCore, MadeSection, SceneEntity } from "../core/protocol";
import { MAX_ENTITIES } from "../form/caps";
import type { Moment } from "../glide";
import { CORNER, MAX_SECTION_QUADS } from "../mesh/quads";
import { PICTURE_SIZE } from "../pack/pack";
import { rgb, type Tone } from "../palette";
import { shapeOf } from "../shapes";
import type { Graphics } from "./context";
import { type Ink, Labels } from "./labels";
import {
  BLOCKS_FRAGMENT,
  BLOCKS_VERTEX,
  BOXES_FRAGMENT,
  BOXES_VERTEX,
  SKY_FRAGMENT,
  SKY_VERTEX,
} from "./shaders";

/** How wide the eyes see from top to bottom, in degrees, and how far, in blocks. */
const WIDE = 70;
const NEAREST = 0.1;
const FARTHEST = 200;
/** What one sees through is drawn from this much on. */
const THIN = 0.01;
/** A section's length in blocks, its middle, and how far its corners are from it. */
const SECTION = 16;
const MIDDLE = new Vector3(8, 8, 8);
const AROUND = 14;

/** The corners of every quad there can be in a section: 0 1 2, 0 2 3, and so on. */
function cornersOfQuads(): BufferAttribute {
  const corners = new Uint32Array(MAX_SECTION_QUADS * 6);
  const turns = [0, 1, 2, 0, 2, 3] as const;
  for (let n = 0; n < corners.length; n += 1) {
    corners[n] = Math.floor(n / 6) * 4 + (turns[(n % 6) as 0] ?? 0);
  }
  return new BufferAttribute(corners, 1);
}

/** What the development page shows, and a test asks. */
export interface EyesInfo {
  /** Pictures drawn since it was opened. */
  readonly drawn: number;
  readonly sections: number;
  readonly quads: number;
  readonly labels: number;
  /** What the graphics card holds. */
  readonly geometries: number;
  readonly textures: number;
}

/** One picture's sections. */
interface Turn {
  readonly group: Group;
  readonly meshes: Map<string, readonly Mesh[]>;
}

const colour = (value: string) => new Vector3(...rgb(value)).divideScalar(255);

export class Eyes {
  private readonly canvas: HTMLCanvasElement;
  private readonly renderer: WebGLRenderer;
  private readonly scene = new Scene();
  private readonly camera = new PerspectiveCamera(WIDE, 1, NEAREST, FARTHEST);
  private readonly tones: Readonly<
    Record<"sky" | "unknown" | "unknownLine" | "unseen" | "unseenDot", { value: Vector3 }>
  > = {
    sky: { value: new Vector3() },
    unknown: { value: new Vector3() },
    unknownLine: { value: new Vector3() },
    unseen: { value: new Vector3() },
    unseenDot: { value: new Vector3() },
  };
  /** The colours over the horizon and under it. */
  private readonly above = { value: this.tones.sky.value };
  private readonly below = { value: this.tones.unknown.value };
  private readonly tiles: { value: DataArrayTexture } = { value: noTiles() };
  private readonly solid = this.faces(0.5, false);
  private readonly blended = this.faces(THIN, true);
  private readonly sky: Mesh<BufferGeometry, ShaderMaterial>;
  private readonly boxes: InstancedMesh<BoxGeometry, ShaderMaterial>;
  private readonly boxTones = new InstancedBufferAttribute(new Float32Array(3 * MAX_ENTITIES), 3);
  private readonly labels = new Labels();
  /** All pictures' sections, at their places in the world. */
  private readonly blocks = new Group();
  /** The corner the card counts from: whole sections, so that what goes on over them stays. */
  private readonly origin = new Vector3();
  private readonly turns = new Map<number, Turn>();
  private shown = 0;
  /**
   * One list that all sections share, 1.5 MB. three.js frees a geometry's list with the geometry,
   * whoever else goes by it. So it's the sky's, which is there as long as the eyes are, and a
   * section gives it back before it goes.
   */
  private readonly corners = cornersOfQuads();
  private ink: Ink | undefined;
  private size = { width: 0, height: 0, ratio: 0 };
  private drawn = 0;
  private readonly onLost: () => void;
  private readonly onRestored: () => void;
  private lost = false;

  /** `told` is called when the graphics card goes away, and when it's back. */
  constructor({ canvas, context }: Graphics, told: (lost: boolean) => void) {
    this.canvas = canvas;
    this.renderer = new WebGLRenderer({ canvas, context });
    this.renderer.autoClear = false;
    this.sky = this.skies();
    const box = new BoxGeometry(1, 1, 1).translate(0, 0.5, 0);
    box.setAttribute("tone", this.boxTones);
    this.boxes = new InstancedMesh(
      box,
      new ShaderMaterial({
        glslVersion: GLSL3,
        vertexShader: BOXES_VERTEX,
        fragmentShader: BOXES_FRAGMENT,
      }),
      MAX_ENTITIES,
    );
    this.boxes.instanceMatrix.setUsage(DynamicDrawUsage);
    this.boxes.frustumCulled = false;
    this.boxes.count = 0;
    this.camera.rotation.order = "YXZ";
    this.scene.add(this.sky, this.blocks, this.boxes, this.labels.group);
    // three.js listens first: it sets everything up again, and sends the card all it had.
    this.onLost = () => {
      this.lost = true;
      told(true);
    };
    this.onRestored = () => {
      this.lost = false;
      told(false);
    };
    canvas.addEventListener("webglcontextlost", this.onLost);
    canvas.addEventListener("webglcontextrestored", this.onRestored);
  }

  /** The app's colours and letters. */
  paint(ink: Ink): void {
    this.ink = ink;
    for (const [tone, uniform] of Object.entries(this.tones)) {
      uniform.value.copy(colour(ink.palette[tone as Tone]));
    }
    this.labels.paint(ink);
  }

  /** Takes what the core made. */
  take(message: Extract<FromCore, { kind: "textures" | "sections" | "show" }>): void {
    switch (message.kind) {
      case "textures":
        this.tiles.value.dispose();
        this.tiles.value =
          message.count === 0 ? noTiles() : tilesOf(message.pixels, message.count, true);
        break;
      case "sections":
        this.sections(message.turn, message.made, message.gone);
        break;
      case "show":
        this.show(message.turn);
        break;
    }
  }

  private turnOf(number: number): Turn {
    let turn = this.turns.get(number);
    if (turn === undefined) {
      turn = { group: new Group(), meshes: new Map() };
      turn.group.visible = number === this.shown;
      this.turns.set(number, turn);
      this.blocks.add(turn.group);
    }
    return turn;
  }

  private sections(number: number, made: readonly MadeSection[], gone: readonly string[]): void {
    const turn = this.turnOf(number);
    for (const key of gone) {
      this.drop(turn, key);
    }
    for (const section of made) {
      this.drop(turn, section.key);
      const meshes = [
        { quads: section.solid, material: this.solid },
        { quads: section.blended, material: this.blended },
      ]
        .filter(({ quads }) => quads.length > 0)
        .map(({ quads, material }) => {
          const mesh = new Mesh(this.geometry(quads), material);
          mesh.position.set(section.x, section.y, section.z).multiplyScalar(SECTION);
          mesh.matrixAutoUpdate = false;
          mesh.updateMatrix();
          turn.group.add(mesh);
          return mesh;
        });
      turn.meshes.set(section.key, meshes);
    }
  }

  private drop(turn: Turn, key: string): void {
    for (const mesh of turn.meshes.get(key) ?? []) {
      turn.group.remove(mesh);
      mesh.geometry.setIndex(null);
      mesh.geometry.dispose();
    }
    turn.meshes.delete(key);
  }

  /** From now on this picture is the one that's seen, and the ones before it are freed. */
  private show(number: number): void {
    this.shown = number;
    this.turnOf(number).group.visible = true;
    for (const [other, turn] of this.turns) {
      if (other !== number) {
        this.forget(other, turn);
      }
    }
  }

  private forget(number: number, turn: Turn): void {
    for (const key of [...turn.meshes.keys()]) {
      this.drop(turn, key);
    }
    this.blocks.remove(turn.group);
    this.turns.delete(number);
  }

  private geometry(quads: Int16Array<ArrayBuffer>): BufferGeometry {
    const count = quads.length / (4 * CORNER);
    const buffer = new InterleavedBuffer(quads, CORNER);
    const geometry = new BufferGeometry();
    for (const [name, offset] of [
      ["place", 0],
      ["paint", 4],
    ] as const) {
      const attribute = new InterleavedBufferAttribute(buffer, 4, offset);
      // The shader reads whole numbers; the types don't know that this kind has the field too.
      Object.assign(attribute, { gpuType: IntType });
      geometry.setAttribute(name, attribute);
    }
    geometry.setIndex(this.corners);
    geometry.setDrawRange(0, count * 6);
    geometry.boundingSphere = new Sphere(MIDDLE, AROUND);
    return geometry;
  }

  private faces(least: number, transparent: boolean): ShaderMaterial {
    return new ShaderMaterial({
      glslVersion: GLSL3,
      vertexShader: BLOCKS_VERTEX,
      fragmentShader: BLOCKS_FRAGMENT,
      uniforms: {
        tiles: this.tiles,
        least: { value: least },
        unknown: this.tones.unknown,
        unknownLine: this.tones.unknownLine,
        unseen: this.tones.unseen,
        unseenDot: this.tones.unseenDot,
      },
      transparent,
      depthWrite: !transparent,
    });
  }

  private skies(): Mesh<BufferGeometry, ShaderMaterial> {
    const geometry = new BufferGeometry();
    const all = new Float32Array([-1, -1, 0, 3, -1, 0, -1, 3, 0]);
    geometry.setAttribute("position", new BufferAttribute(all, 3));
    // Its one triangle is the list's first, 0 1 2.
    geometry.setIndex(this.corners);
    geometry.setDrawRange(0, 3);
    const sky = new Mesh(
      geometry,
      new ShaderMaterial({
        glslVersion: GLSL3,
        vertexShader: SKY_VERTEX,
        fragmentShader: SKY_FRAGMENT,
        uniforms: { sky: this.above, ground: this.below },
        depthTest: false,
        depthWrite: false,
      }),
    );
    sky.frustumCulled = false;
    sky.renderOrder = -1;
    return sky;
  }

  /** Draws one picture, as large as its place is on the page, in CSS pixels. */
  draw(moment: Moment | undefined, width: number, height: number, ratio: number): void {
    if (this.lost || width < 1 || height < 1) {
      return;
    }
    this.resize(width, height, ratio);
    const covered = moment?.covered;
    const seen = covered === undefined;
    this.boxes.visible = moment !== undefined && seen;
    this.labels.group.visible = this.boxes.visible;
    this.blocks.visible = seen;
    // In a block there's no sky: all around is what nobody can see, or what isn't known.
    this.above.value = (seen ? this.tones.sky : this.coverOf(covered)).value;
    this.below.value = (seen ? this.tones.unknown : this.coverOf(covered)).value;
    if (moment !== undefined) {
      const { bot, look } = moment;
      const { origin } = this;
      origin.set(bot.x, bot.y, bot.z).divideScalar(SECTION).floor().multiplyScalar(SECTION);
      this.blocks.position.copy(origin).negate();
      const entities = moment.entities.map((one) => ({
        ...one,
        x: one.x - origin.x,
        y: one.y - origin.y,
        z: one.z - origin.z,
      }));
      this.camera.position.set(bot.x, bot.y + moment.eyes, bot.z).sub(origin);
      // The game's 0 looks south, and its numbers grow to the west; here 0 looks north.
      this.camera.rotation.y = Math.PI - radians(look.yaw);
      this.camera.rotation.x = -radians(look.pitch);
      this.place(entities);
      this.labels.place(entities, this.camera, { width, height });
    }
    this.renderer.clear();
    this.renderer.render(this.scene, this.camera);
    this.drawn += 1;
  }

  private coverOf(covered: "block" | "unknown"): { value: Vector3 } {
    return covered === "block" ? this.tones.unseen : this.tones.unknown;
  }

  private resize(width: number, height: number, ratio: number): void {
    const { size } = this;
    if (size.width !== width || size.height !== height || size.ratio !== ratio) {
      this.size = { width, height, ratio };
      this.renderer.setPixelRatio(ratio);
      // `false`: the canvas's size on the page is the stylesheet's, and its style stays untouched.
      this.renderer.setSize(width, height, false);
      this.camera.aspect = width / height;
      this.camera.updateProjectionMatrix();
    }
  }

  private readonly matrix = new Matrix4();
  private readonly turn = new Quaternion();
  private readonly spot = new Vector3();
  private readonly extent = new Vector3();

  /** Puts a box where each of them is, counted from the origin. */
  private place(entities: readonly SceneEntity[]): void {
    const { ink, boxes } = this;
    const all = ink === undefined ? [] : entities.slice(0, MAX_ENTITIES);
    all.forEach((entity, n) => {
      const { tone } = shapeOf(entity.kind);
      // One without a size is still something.
      const width = Math.max(entity.width, 0.1);
      this.spot.set(entity.x, entity.y, entity.z);
      this.turn.setFromAxisAngle(UP, -radians(entity.yaw));
      this.extent.set(width, Math.max(entity.height, 0.1), width);
      boxes.setMatrixAt(n, this.matrix.compose(this.spot, this.turn, this.extent));
      const [red, green, blue] = rgb(ink?.palette[tone] ?? "");
      this.boxTones.setXYZ(n, red / 255, green / 255, blue / 255);
    });
    boxes.count = all.length;
    boxes.instanceMatrix.needsUpdate = true;
    this.boxTones.needsUpdate = true;
  }

  info(): EyesInfo {
    const meshes = [...this.turns.values()].flatMap(({ meshes }) => [...meshes.values()].flat());
    const { geometries, textures } = this.renderer.info.memory;
    return {
      drawn: this.drawn,
      sections: meshes.length,
      quads: meshes.reduce((sum, { geometry }) => sum + geometry.drawRange.count / 6, 0),
      labels: this.labels.count,
      geometries,
      textures,
    };
  }

  /** Frees everything, and the graphics card's own memory at once. */
  close(): void {
    this.canvas.removeEventListener("webglcontextlost", this.onLost);
    this.canvas.removeEventListener("webglcontextrestored", this.onRestored);
    for (const [number, turn] of this.turns) {
      this.forget(number, turn);
    }
    this.labels.clear();
    this.tiles.value.dispose();
    for (const { geometry, material } of [this.sky, this.boxes]) {
      geometry.dispose();
      material.dispose();
    }
    this.boxes.dispose();
    this.solid.dispose();
    this.blended.dispose();
    this.renderer.dispose();
    // The browser keeps a context until its canvas is collected, and it has room for only a few.
    this.renderer.forceContextLoss();
    this.canvas.remove();
  }
}

const UP = new Vector3(0, 1, 0);

function radians(degrees: number): number {
  return (degrees * Math.PI) / 180;
}

/** One white picture, for a pack without any. */
function noTiles(): DataArrayTexture {
  return tilesOf(new Uint8Array([255, 255, 255, 255]), 1, false);
}

/** Pictures as the graphics card takes them, all in one. */
function tilesOf(pixels: Uint8Array<ArrayBuffer>, count: number, whole: boolean): DataArrayTexture {
  const size = whole ? PICTURE_SIZE : 1;
  const tiles = new DataArrayTexture(pixels, size, size, count);
  tiles.format = RGBAFormat;
  tiles.colorSpace = NoColorSpace;
  tiles.wrapS = RepeatWrapping;
  tiles.wrapT = RepeatWrapping;
  tiles.magFilter = NearestFilter;
  tiles.minFilter = whole ? NearestMipmapLinearFilter : NearestFilter;
  tiles.generateMipmaps = whole;
  tiles.needsUpdate = true;
  return tiles;
}
