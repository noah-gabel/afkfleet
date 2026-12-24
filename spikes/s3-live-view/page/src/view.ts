// The renderer: one mesh a section, one texture layer a tile, two materials.
import {
  BoxGeometry,
  BufferAttribute,
  BufferGeometry,
  Color,
  DataArrayTexture,
  DynamicDrawUsage,
  GLSL3,
  Group,
  InstancedMesh,
  Int16BufferAttribute,
  InterleavedBuffer,
  InterleavedBufferAttribute,
  IntType,
  Matrix4,
  Mesh,
  MeshBasicMaterial,
  NearestFilter,
  NearestMipmapLinearFilter,
  NoColorSpace,
  PerspectiveCamera,
  RepeatWrapping,
  RGBAFormat,
  Scene,
  ShaderMaterial,
  Sphere,
  Vector3,
  WebGLRenderer,
} from "three";

import { type Meshed, Mesher, type Pack, type Quads } from "./mesh";
import type { World } from "./world";

// The tints are our own round numbers, as textures/src/colors.rs has them: grass, leaves, water,
// redstone.
const VERTEX = `
in ivec4 place;
in ivec4 paint;
out vec3 at;
flat out vec3 shade;
const float SHADES[6] = float[6](0.5, 1.0, 0.8, 0.8, 0.6, 0.6);
const vec3 TINTS[5] = vec3[5](
  vec3(1.0), vec3(0.4, 0.7, 0.2), vec3(0.3, 0.5, 0.1), vec3(0.2, 0.4, 1.0), vec3(0.8, 0.1, 0.1));
void main() {
  at = vec3(vec2(paint.xy) / 256.0, float(paint.z));
  shade = SHADES[place.w] * TINTS[paint.w];
  gl_Position = projectionMatrix * modelViewMatrix * vec4(vec3(place.xyz) / 256.0, 1.0);
}`;
const FRAGMENT = `
precision highp sampler2DArray;
uniform sampler2DArray tiles;
uniform float least;
in vec3 at;
flat in vec3 shade;
out vec4 color;
void main() {
  color = texture(tiles, at);
  if (color.a < least) discard;
  // The canvas has an alpha channel: a cut-out texel at a distance would let the page through.
  if (least == 0.5) color.a = 1.0;
  color.rgb *= shade;
}`;

export class View {
  readonly renderer: WebGLRenderer;
  readonly scene = new Scene();
  readonly camera = new PerspectiveCamera(70, 1, 0.1, 400);
  readonly mesher: Mesher;
  private readonly sections = new Group();
  private readonly meshes = new Map<number, Mesh[]>();
  private readonly solid: ShaderMaterial;
  private readonly blended: ShaderMaterial;
  /** 0 1 2, 0 2 3 for every quad: one buffer all sections share. */
  private index = new BufferAttribute(new Uint32Array(0), 1);
  private readonly mobs: InstancedMesh;
  triangles = 0;
  bytes = 0;

  constructor(
    canvas: HTMLCanvasElement,
    readonly world: World,
    pack: Pack,
    pixels: ArrayBuffer,
    greedy: boolean,
  ) {
    this.renderer = new WebGLRenderer({ canvas, antialias: true, powerPreference: "low-power" });
    this.renderer.setClearColor(new Color(0xa0c0e0));
    const tiles = new DataArrayTexture(new Uint8Array(pixels), 16, 16, pack.layers);
    tiles.format = RGBAFormat;
    // The shader hands the texture's values on as they are, so nothing converts them.
    tiles.colorSpace = NoColorSpace;
    tiles.wrapS = RepeatWrapping;
    tiles.wrapT = RepeatWrapping;
    tiles.magFilter = NearestFilter;
    tiles.minFilter = NearestMipmapLinearFilter;
    tiles.generateMipmaps = true;
    tiles.needsUpdate = true;
    const material = (least: number, transparent: boolean) =>
      new ShaderMaterial({
        glslVersion: GLSL3,
        vertexShader: VERTEX,
        fragmentShader: FRAGMENT,
        uniforms: { tiles: { value: tiles }, least: { value: least } },
        transparent,
        depthWrite: !transparent,
      });
    this.solid = material(0.5, false);
    this.blended = material(0.01, true);
    this.mesher = new Mesher(world, pack, greedy);
    this.mobs = new InstancedMesh(
      new BoxGeometry(0.6, 1.2, 0.6).translate(0, 0.6, 0),
      new MeshBasicMaterial({ color: 0xe06060 }),
      512,
    );
    this.mobs.instanceMatrix.setUsage(DynamicDrawUsage);
    this.mobs.count = 0;
    this.mobs.frustumCulled = false;
    this.scene.add(this.sections, this.mobs);
  }

  resize(width: number, height: number, ratio: number): void {
    this.renderer.setPixelRatio(ratio);
    // `false`: the canvas's size is the stylesheet's, and nothing is written to its style.
    this.renderer.setSize(width, height, false);
    this.camera.aspect = width / height;
    this.camera.updateProjectionMatrix();
  }

  /** Meshes the sections again; how long the quads took, and how long their hand-over. */
  update(keys: Iterable<number>): { mesh: number; upload: number } {
    let mesh = 0;
    let upload = 0;
    for (const key of keys) {
      const start = performance.now();
      const quads = this.mesher.section(key);
      const made = performance.now();
      this.replace(key, quads);
      mesh += made - start;
      upload += performance.now() - made;
    }
    return { mesh, upload };
  }

  private replace(key: number, quads: Meshed): void {
    for (const old of this.meshes.get(key) ?? []) {
      this.triangles -= old.userData.quads * 2;
      this.bytes -= old.userData.quads * 64;
      this.sections.remove(old);
      old.geometry.dispose();
    }
    const { side, height, radius, minY } = this.world;
    const section = key % height;
    const chunk = (key - section) / height;
    const cx = chunk % side;
    const list: Mesh[] = [];
    for (const [part, material] of [
      [quads.solid, this.solid],
      [quads.blended, this.blended],
    ] as const) {
      if (part.count === 0) {
        continue;
      }
      const mesh = new Mesh(this.geometry(part), material);
      mesh.position.set(
        (cx - radius) * 16,
        minY + section * 16,
        ((chunk - cx) / side - radius) * 16,
      );
      mesh.matrixAutoUpdate = false;
      mesh.updateMatrix();
      mesh.userData.quads = part.count;
      this.triangles += part.count * 2;
      this.bytes += part.count * 64;
      this.sections.add(mesh);
      list.push(mesh);
    }
    this.meshes.set(key, list);
  }

  private geometry(quads: Quads): BufferGeometry {
    if (this.index.count < quads.count * 6) {
      const room = Math.max(4096, quads.count * 2);
      const index = new Uint32Array(room * 6);
      for (let q = 0; q < room; q += 1) {
        index.set([q * 4, q * 4 + 1, q * 4 + 2, q * 4, q * 4 + 2, q * 4 + 3], q * 6);
      }
      this.index = new BufferAttribute(index, 1);
    }
    const geometry = new BufferGeometry();
    const data = quads.data.slice(0, quads.count * 32);
    const corners = new Int16BufferAttribute(data, 4);
    // Two attributes a corner, one behind the other in one buffer of integers.
    const { place, paint } = interleave(corners);
    geometry.setAttribute("place", place);
    geometry.setAttribute("paint", paint);
    geometry.setIndex(this.index);
    geometry.setDrawRange(0, quads.count * 6);
    geometry.boundingSphere = new Sphere(new Vector3(8, 8, 8), 16);
    return geometry;
  }

  private readonly at = new Matrix4();
  /** Places the entities `part` of the way from their last place to their newest. */
  entities(part: number): void {
    let n = 0;
    for (const { from, to } of this.world.entities.values()) {
      if (n >= 512) {
        break;
      }
      const mix = (axis: 0 | 1 | 2) => from[axis] + (to[axis] - from[axis]) * part;
      this.at.makeTranslation(
        mix(0) + this.origin.x,
        mix(1) + this.origin.y,
        mix(2) + this.origin.z,
      );
      this.mobs.setMatrixAt(n, this.at);
      n += 1;
    }
    this.mobs.count = n;
    this.mobs.instanceMatrix.needsUpdate = true;
  }
  /** Where the bot stood at the snapshot. */
  readonly origin = new Vector3(8, 0, 8);

  draw(): void {
    this.renderer.render(this.scene, this.camera);
  }
}

function interleave(corners: BufferAttribute): {
  place: InterleavedBufferAttribute;
  paint: InterleavedBufferAttribute;
} {
  const buffer = new InterleavedBuffer(corners.array as Int16Array, 8);
  const part = (offset: number) => {
    const attribute = new InterleavedBufferAttribute(buffer, 4, offset);
    // Read by the shader as whole numbers.
    Object.assign(attribute, { gpuType: IntType });
    return attribute;
  };
  return { place: part(0), paint: part(4) };
}
