// The live view's picture in 3D: chunks around the bot, who's there as boxes with their names, no light, and
// the edge of what's known fading into the sky. It asks for everything it shows once a frame and keeps no
// world of its own, so the app decides what there's to see. Nothing exists before it's made, and `end` gives
// all of it back, the PC's drawing as well.
import {
  BufferAttribute,
  BufferGeometry,
  Color,
  type DataArrayTexture,
  GLSL3,
  Group,
  InterleavedBuffer,
  InterleavedBufferAttribute,
  Mesh,
  PerspectiveCamera,
  ShaderMaterial,
  Scene as Stage,
  Vector3,
  WebGLRenderer,
} from "three";
import { namedIn, type Scene, type Seen, shortName } from "./beings";
import { BODIES, BUSHES, isWall, type Rgb } from "./blocks";
import { GROUND, type Land, type LandId, landIn, stageAt } from "./land";
import {
  bodyMesh,
  CHUNK,
  type Mesh as Made,
  markMesh,
  meshOf,
  PER_CORNER,
  plantsMesh,
  type TileAt,
} from "./mesh";
import { appsRows, callIt, freeRow, nameTag, ROW, type Taken } from "./nameTag";

/** Where the camera is, beside the bot's own look or around it. */
export interface Camera {
  /** To the left of where the bot looks, or of its back. */
  yaw: number;
  /** Up from where the bot looks, or how high over it. */
  pitch: number;
  /** How far from it, in blocks. Only from outside. */
  far: number;
  /** Whether it's on its way back: a hand's own movement is followed at once. */
  isEased: boolean;
}

export interface Tiles {
  texture: DataArrayTexture;
  at: TileAt;
}

export interface Asked {
  scene: Scene | null;
  camera: Camera;
  /** Chunks each way. */
  reach: number;
  /** Pictures a second, at most. */
  rate: number;
  /** The camera goes at once wherever it goes. */
  isStill: boolean;
}

const DAY: Rgb = [0.64, 0.79, 0.92];
const SKY: Readonly<Record<LandId, Rgb>> = { farm: DAY, hole: DAY, lobby: [0.55, 0.69, 0.87] };
const EARTH: Rgb = [0.13, 0.12, 0.11];
const MARK: Rgb = [0.98, 0.79, 0.22];
const DEGREE = Math.PI / 180;
/** How much is seen, in degrees: at most so high, and at most so wide. */
const LENS = { eyes: { high: 70, wide: 100 }, outside: { high: 55, wide: 84 } };
const EYES = 1.62;
/** The bot's middle, which the camera from outside looks at. */
const MIDDLE = 1.2;
/** How wide the hole is that's cut into whatever stands between the camera and the bot, in blocks. */
const CUT = 2.7;
/** How far on this side of the bot the camera from outside looks, as a part of how far away it is. */
const LEAD = 0.12;

const VERTEX = `
in vec3 paint;
in vec2 how;
out vec3 vAt;
out vec3 vPaint;
flat out vec2 vHow;
void main() {
  vec4 at = modelMatrix * vec4(position, 1.0);
  vAt = at.xyz;
  vPaint = paint;
  vHow = how;
  gl_Position = projectionMatrix * viewMatrix * at;
}`;

const FRAGMENT = `
precision highp float;
precision highp sampler2DArray;
in vec3 vAt;
in vec3 vPaint;
flat in vec2 vHow;
uniform sampler2DArray tiles;
uniform vec3 sky;
uniform vec3 middle;
uniform vec2 edge;
uniform vec3 eye;
uniform float cut;
out vec4 colour;

float chance(vec3 at) {
  return fract(sin(dot(at, vec3(12.9898, 78.233, 37.719))) * 43758.5453);
}

void main() {
  float side = vHow.x;
  float tile = vHow.y;
  if (cut > 0.0 && tile > -2.5 && vAt.y > middle.y - 0.1) {
    vec3 way = middle - eye;
    float along = dot(vAt - eye, way) / dot(way, way);
    if (along < 1.0 && distance(vAt, eye + way * along) < cut) {
      discard;
    }
  }
  vec3 is = vPaint;
  if (tile > -0.5) {
    vec2 place = side < 1.5 ? vec2(vAt.z, -vAt.y) : side < 3.5 ? vAt.xz : vec2(vAt.x, -vAt.y);
    if (side > 5.5) {
      place = vec2(vPaint.x, 1.0 - vPaint.y);
      is = vec3(1.0);
    }
    vec4 drawn = texture(tiles, vec3(place, tile));
    if (drawn.a < 0.5) {
      discard;
    }
    is *= drawn.rgb;
  } else if (tile > -2.5) {
    vec3 out_ = side < 0.5 ? vec3(1, 0, 0) : side < 1.5 ? vec3(-1, 0, 0) : side < 2.5 ? vec3(0, 1, 0)
      : side < 3.5 ? vec3(0, -1, 0) : side < 4.5 ? vec3(0, 0, 1) : vec3(0, 0, -1);
    is *= 0.92 + 0.12 * chance(floor(vAt - out_ * 0.02));
    if (tile < -1.5 && chance(floor(vAt * 5.0 + 0.01)) > 0.84) {
      is = vec3(0.8, 0.13, 0.16);
    }
  }
  float shade = side < 1.5 ? 0.82 : side < 2.5 ? 1.0 : side < 3.5 ? 0.6 : side < 5.5 ? 0.7 : 0.95;
  float far = distance(vAt.xz, middle.xz);
  colour = vec4(mix(is * shade, sky, smoothstep(edge.x, edge.y, far)), 1.0);
}`;

const NO_TILES: TileAt = () => -1;
const keyOf = (x: number, z: number) => `${x} ${z}`;

function geometryOf({ corners, indices }: Made): BufferGeometry {
  const geometry = new BufferGeometry();
  const all = new InterleavedBuffer(corners, PER_CORNER);
  geometry.setAttribute("position", new InterleavedBufferAttribute(all, 3, 0));
  geometry.setAttribute("paint", new InterleavedBufferAttribute(all, 3, 3));
  geometry.setAttribute("how", new InterleavedBufferAttribute(all, 2, 6));
  geometry.setIndex(new BufferAttribute(indices, 1));
  return geometry;
}

export class Picture {
  readonly canvas: HTMLCanvasElement;
  private readonly renderer: WebGLRenderer;
  private readonly stage = new Stage();
  private readonly lens = new PerspectiveCamera(65, 1, 0.08, 400);
  private readonly material: ShaderMaterial;
  private readonly chunks = new Map<string, { mesh: Mesh; made: string }>();
  private readonly bodies = new Map<string, { group: Group; kind: string }>();
  private readonly names = new Map<string, HTMLSpanElement>();
  private readonly hidden = new Map<string, boolean>();
  private readonly mark: Mesh;
  private plants: Mesh | null = null;
  private plantsAre = "";
  private land: LandId | null = null;
  private frame = 0;
  private last = 0;
  private looked = 0;
  /** Where the camera has got to. */
  private is: { yaw: number; pitch: number; far: number } | null = null;
  private sees = "";
  /** What's said over the picture, at its upper left: no name lies under it. */
  private apps: readonly Taken[] = [];
  private readonly watch: ResizeObserver;

  /** Throws where this PC can't draw it. */
  constructor(
    private readonly place: HTMLElement,
    private readonly kind: "eyes" | "outside",
    private readonly tiles: Tiles | null,
    private readonly ask: () => Asked,
    private readonly onDrawn: (isWhole: boolean) => void,
    /** The PC has taken its drawing away: it slept, or its graphics began anew. */
    private readonly onLost: () => void,
  ) {
    this.renderer = new WebGLRenderer({ antialias: true, powerPreference: "low-power" });
    this.canvas = this.renderer.domElement;
    this.canvas.dataset.name = "view-picture";
    this.canvas.className = "absolute inset-0 size-full";
    this.canvas.setAttribute("aria-hidden", "true");
    this.material = new ShaderMaterial({
      glslVersion: GLSL3,
      vertexShader: VERTEX,
      fragmentShader: FRAGMENT,
      uniforms: {
        tiles: { value: tiles?.texture ?? null },
        sky: { value: new Color() },
        middle: { value: new Vector3() },
        eye: { value: new Vector3() },
        edge: { value: [40, 60] },
        cut: { value: kind === "outside" ? CUT : 0 },
      },
    });
    this.mark = new Mesh(geometryOf(markMesh(MARK)), this.material);
    this.mark.visible = false;
    this.stage.add(this.mark);
    this.canvas.addEventListener("webglcontextlost", this.gone);
    place.prepend(this.canvas);
    this.watch = new ResizeObserver(() => this.resize());
    this.watch.observe(place);
    this.resize();
    this.frame = requestAnimationFrame(this.draw);
  }

  /** As if the PC had taken its drawing away. */
  lose() {
    this.renderer.forceContextLoss();
  }

  private readonly gone = (event: Event) => {
    event.preventDefault();
    cancelAnimationFrame(this.frame);
    this.onLost();
  };

  /** Gives back all it had. */
  end() {
    cancelAnimationFrame(this.frame);
    this.canvas.removeEventListener("webglcontextlost", this.gone);
    this.watch.disconnect();
    this.empty();
    this.mark.geometry.dispose();
    this.material.dispose();
    this.tiles?.texture.dispose();
    this.renderer.dispose();
    this.renderer.forceContextLoss();
    this.canvas.remove();
    delete this.place.dataset.sees;
    delete this.place.dataset.late;
  }

  private empty() {
    for (const { mesh } of this.chunks.values()) {
      this.stage.remove(mesh);
      mesh.geometry.dispose();
    }
    this.chunks.clear();
    for (const { group } of this.bodies.values()) {
      this.takeOut(group);
    }
    this.bodies.clear();
    for (const name of this.names.values()) {
      name.remove();
    }
    this.names.clear();
    this.hidden.clear();
    if (this.plants !== null) {
      this.stage.remove(this.plants);
      this.plants.geometry.dispose();
      this.plants = null;
      this.plantsAre = "";
    }
  }

  private takeOut(group: Group) {
    this.stage.remove(group);
    for (const part of group.children) {
      if (part instanceof Mesh) {
        part.geometry.dispose();
      }
    }
  }

  private resize() {
    const { clientWidth, clientHeight } = this.place;
    if (clientWidth === 0 || clientHeight === 0) {
      return;
    }
    // More than one and a half of the screen's points for each of its own costs more than it shows.
    this.renderer.setPixelRatio(Math.min(1.5, window.devicePixelRatio));
    this.renderer.setSize(clientWidth, clientHeight, false);
    this.lens.aspect = clientWidth / clientHeight;
    // The room is wide and low. A lens as high as usual would be so wide there that it bends what's at the sides.
    const { high, wide } = LENS[this.kind];
    const fits = 2 * Math.atan(Math.tan((wide * DEGREE) / 2) / this.lens.aspect);
    this.lens.fov = Math.min(high, fits / DEGREE);
    this.lens.updateProjectionMatrix();
    this.last = 0;
  }

  private readonly draw = (time: number) => {
    this.frame = requestAnimationFrame(this.draw);
    const asked = this.ask();
    const { scene } = asked;
    // A few milliseconds early counts: a screen's own pictures don't come to a whole number of these.
    if (scene === null || time - this.last < 1_000 / asked.rate - 4) {
      return;
    }
    const passed = Math.min(0.2, (time - this.last) / 1_000);
    this.last = time;
    if (this.land !== scene.land) {
      this.empty();
      this.land = scene.land;
      this.is = null;
    }
    const land = landIn(scene);
    const isWhole = this.load(land, scene, asked.reach);
    this.grow(land, scene, asked.reach);
    this.aim(scene, asked, passed);
    this.stand(scene);
    this.colour(scene, asked.reach);
    this.renderer.render(this.stage, this.lens);
    this.name(land, scene, time);
    this.onDrawn(isWhole);
    this.canvas.dataset.frames = String(Number(this.canvas.dataset.frames ?? 0) + 1);
    this.place.dataset.late = scene.late.toFixed(1);
  };

  /** The chunks around the bot, the nearest first and two in each picture. The answer: whether all are there. */
  private load(land: Land, { bot, now }: Scene, reach: number): boolean {
    const [cx, cz] = [Math.floor(bot.x / CHUNK), Math.floor(bot.z / CHUNK)];
    const wanted: { x: number; z: number; far: number }[] = [];
    for (let x = cx - reach; x <= cx + reach; x += 1) {
      for (let z = cz - reach; z <= cz + reach; z += 1) {
        wanted.push({ x, z, far: Math.max(Math.abs(x - cx), Math.abs(z - cz)) });
      }
    }
    const keys = new Set(wanted.map(({ x, z }) => keyOf(x, z)));
    for (const [key, { mesh }] of this.chunks) {
      if (!keys.has(key)) {
        this.stage.remove(mesh);
        mesh.geometry.dispose();
        this.chunks.delete(key);
      }
    }
    let left = 2;
    for (const { x, z } of wanted.sort((one, other) => one.far - other.far)) {
      const key = keyOf(x, z);
      const made = madeOf(land, x, z, now);
      const old = this.chunks.get(key);
      if (old?.made === made) {
        continue;
      }
      if (left === 0) {
        return false;
      }
      left -= 1;
      if (old !== undefined) {
        this.stage.remove(old.mesh);
        old.mesh.geometry.dispose();
      }
      const tileAt = this.tiles?.at ?? NO_TILES;
      const mesh = new Mesh(
        geometryOf(meshOf(land, x * CHUNK, z * CHUNK, now, tileAt)),
        this.material,
      );
      this.stage.add(mesh);
      this.chunks.set(key, { mesh, made });
    }
    return true;
  }

  /** The bushes, each as far as it has grown. */
  private grow(land: Land, { bot, now, isPicked }: Scene, reach: number) {
    const [cx, cz] = [Math.floor(bot.x / CHUNK), Math.floor(bot.z / CHUNK)];
    const far = (at: number, middle: number) => Math.abs(Math.floor(at / CHUNK) - middle);
    const plants = land.bushes
      .filter(({ x, z }) => far(x, cx) <= reach && far(z, cz) <= reach)
      .map((place) => ({ ...place, stage: stageAt(place.x, place.z, now, isPicked) }));
    const are = `${cx} ${cz} ${reach} ${plants.map(({ stage }) => stage).join("")}`;
    if (are === this.plantsAre) {
      return;
    }
    this.plantsAre = are;
    const geometry = geometryOf(
      plantsMesh(
        plants.map(({ stage, ...place }) => {
          const { tile, ...bush } = BUSHES[stage];
          return { ...place, ...bush, tile: (this.tiles?.at ?? NO_TILES)(tile) };
        }),
      ),
    );
    if (this.plants === null) {
      this.plants = new Mesh(geometry, this.material);
      this.stage.add(this.plants);
    } else {
      this.plants.geometry.dispose();
      this.plants.geometry = geometry;
    }
  }

  private aim({ bot, pitch }: Scene, { camera, isStill }: Asked, passed: number) {
    const to = { yaw: camera.yaw, pitch: camera.pitch, far: camera.far };
    const part = isStill || !camera.isEased || this.is === null ? 1 : 1 - Math.exp(-passed * 9);
    const { is } = this;
    this.is =
      is === null
        ? to
        : {
            yaw: is.yaw + (to.yaw - is.yaw) * part,
            pitch: is.pitch + (to.pitch - is.pitch) * part,
            far: is.far + (to.far - is.far) * part,
          };
    const now = this.is;
    this.lens.rotation.order = "YXZ";
    if (this.kind === "eyes") {
      this.lens.position.set(bot.x, bot.y + EYES, bot.z);
      this.lens.rotation.set(clampUp(pitch + now.pitch), bot.yaw + now.yaw, 0);
      return;
    }
    // Around it, and always from its south at first, whichever way it looks: the picture doesn't turn with it.
    // It looks at a place on this side of the bot: what's behind it is wanted as much as what's in front.
    const flat = (Math.cos(now.pitch) + LEAD) * now.far;
    this.lens.position.set(
      bot.x + Math.sin(now.yaw) * flat,
      bot.y + MIDDLE + Math.sin(now.pitch) * now.far,
      bot.z + Math.cos(now.yaw) * flat,
    );
    this.lens.rotation.set(-now.pitch, now.yaw, 0);
  }

  /** Puts everybody where they are, and takes out who's gone. */
  private stand({ bot, others, spot }: Scene) {
    const all = this.kind === "eyes" ? others : [bot, ...others];
    for (const [id, { group }] of this.bodies) {
      if (!all.some((one) => one.id === id)) {
        this.takeOut(group);
        this.bodies.delete(id);
        this.names.get(id)?.remove();
        this.names.delete(id);
        this.hidden.delete(id);
      }
    }
    for (const one of all) {
      let body = this.bodies.get(one.id);
      if (body === undefined) {
        const group = new Group();
        group.add(new Mesh(geometryOf(bodyMesh(BODIES[one.kind])), this.material));
        this.stage.add(group);
        body = { group, kind: one.kind };
        this.bodies.set(one.id, body);
      }
      body.group.position.set(one.x, one.y, one.z);
      body.group.rotation.set(0, one.yaw, 0);
    }
    this.mark.visible = this.kind === "outside" && spot !== null;
    if (spot !== null) {
      this.mark.position.set(spot.x, spot.y + 0.01, spot.z);
    }
  }

  private colour({ land, bot }: Scene, reach: number) {
    const { uniforms } = this.material;
    // Beside a hole the camera from outside is in the ground, where there's no sky.
    const isIn = land === "hole" && this.kind === "outside" && this.lens.position.y < GROUND + 1;
    const [red, green, blue] = isIn ? EARTH : SKY[land];
    this.renderer.setClearColor(new Color().setRGB(red, green, blue, "srgb-linear"), 1);
    // What isn't loaded any more fades before its edge is seen. The lobby ends by itself.
    const end = reach * CHUNK + 6;
    const set: Readonly<Record<string, unknown>> = {
      sky: new Color().setRGB(red, green, blue, "srgb-linear"),
      middle: new Vector3(bot.x, bot.y + MIDDLE, bot.z),
      eye: this.lens.position.clone(),
      edge: [end - 9, end],
    };
    for (const [name, value] of Object.entries(set)) {
      const uniform = uniforms[name];
      if (uniform !== undefined) {
        uniform.value = value;
      }
    }
  }

  /** Whether a wall stands between the camera and who's there; what's cut away doesn't. */
  private isBehind(land: Land, one: Seen, scene: Scene): boolean {
    const from = this.lens.position;
    const to = { x: one.x, y: one.y + EYES, z: one.z };
    const long = Math.hypot(to.x - from.x, to.y - from.y, to.z - from.z);
    const middle = { x: scene.bot.x, y: scene.bot.y + MIDDLE, z: scene.bot.z };
    const way = { x: middle.x - from.x, y: middle.y - from.y, z: middle.z - from.z };
    const square = way.x ** 2 + way.y ** 2 + way.z ** 2;
    for (let gone = 0.4; gone < long - 0.4; gone += 0.3) {
      const part = gone / long;
      const at = {
        x: from.x + (to.x - from.x) * part,
        y: from.y + (to.y - from.y) * part,
        z: from.z + (to.z - from.z) * part,
      };
      const [x, y, z] = [Math.floor(at.x), Math.floor(at.y), Math.floor(at.z)];
      if (!isWall(land.blockAt(x, y, z, scene.now))) {
        continue;
      }
      const along =
        ((at.x - from.x) * way.x + (at.y - from.y) * way.y + (at.z - from.z) * way.z) / square;
      const off = Math.hypot(
        at.x - from.x - way.x * along,
        at.y - from.y - way.y * along,
        at.z - from.z - way.z * along,
      );
      if (this.kind === "eyes" || along >= 1 || off >= CUT) {
        return true;
      }
    }
    return false;
  }

  /** Each name stands over its head, small and steady, and isn't there where a wall hides who it is. */
  private name(land: Land, scene: Scene, time: number) {
    // Where a server puts a hundred names, the nearest are what anybody looks for.
    const nearest = namedIn(scene);
    const all = this.kind === "eyes" ? nearest : [scene.bot, ...nearest];
    for (const [id, name] of this.names) {
      if (!all.some((one) => one.id === id)) {
        name.remove();
        this.names.delete(id);
        this.hidden.delete(id);
      }
    }
    const isTime = time - this.looked > 200;
    if (isTime) {
      this.looked = time;
    }
    const { clientWidth, clientHeight } = this.place;
    if (isTime) {
      this.apps = appsRows(this.place);
    }
    const sees: string[] = [];
    const taken = [...this.apps];
    for (const one of all) {
      let name = this.names.get(one.id);
      if (name === undefined) {
        name = nameTag(one.name);
        this.place.append(name);
        this.names.set(one.id, name);
      }
      callIt(name, one.name);
      if (isTime || !this.hidden.has(one.id)) {
        this.hidden.set(one.id, this.isBehind(land, one, scene));
      }
      const at = new Vector3(
        one.x,
        one.y + (one.kind === "cow" || one.kind === "stand" ? 1.8 : 2.35),
        one.z,
      ).project(this.lens);
      const body = new Vector3(one.x, one.y + 1, one.z).project(this.lens);
      const isInside = (point: Vector3) =>
        point.z < 1 && Math.abs(point.x) < 1 && Math.abs(point.y) < 1;
      const isSeen = (isInside(at) || isInside(body)) && this.hidden.get(one.id) !== true;
      name.hidden = !isSeen;
      if (isSeen) {
        const half = name.offsetWidth / 2;
        const x = Math.min(
          clientWidth - half - 2,
          Math.max(half + 2, ((at.x + 1) / 2) * clientWidth),
        );
        const low = clientHeight - ROW;
        const y = Math.min(low, Math.max(2, ((1 - at.y) / 2) * clientHeight - 22));
        const row = freeRow(taken, { x: x - half, y, wide: half * 2 }, 2, low);
        name.hidden = row === null;
        if (row !== null) {
          sees.push(shortName(one.name));
          name.style.transform = `translate(${Math.round(x - half)}px, ${Math.round(row)}px)`;
        }
      }
    }
    const now = sees.join(", ");
    if (now !== this.sees) {
      this.sees = now;
      this.place.dataset.sees = now;
    }
  }
}

/** What a chunk looked like when it was made: another one where a block has changed since. */
const madeOf = (land: Land, cx: number, cz: number, now: number): string =>
  land.changes
    .filter(({ x, z }) => Math.floor(x / CHUNK) === cx && Math.floor(z / CHUNK) === cz)
    .map(({ x, z }) => land.blockAt(x, (land.groundAt(x, z) ?? 0) + 1, z, now))
    .join();

/** Nobody looks further up or down than straight. */
const clampUp = (pitch: number): number => Math.min(1.5, Math.max(-1.5, pitch));
