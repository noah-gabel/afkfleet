// One small check a part of three.js or a way for a texture to reach the GPU: does it work
// under the page's policy with `Object.prototype` frozen?
import {
  AmbientLight,
  BoxGeometry,
  BufferGeometry,
  CanvasTexture,
  Color,
  DataTexture,
  DirectionalLight,
  Float32BufferAttribute,
  Group,
  ImageBitmapLoader,
  InstancedMesh,
  Line,
  LineBasicMaterial,
  Matrix4,
  Mesh,
  MeshBasicMaterial,
  MeshLambertMaterial,
  MeshPhysicalMaterial,
  MeshStandardMaterial,
  PerspectiveCamera,
  Points,
  PointsMaterial,
  Raycaster,
  Scene,
  Sprite,
  SpriteMaterial,
  type Texture,
  TextureLoader,
  Vector2,
  WebGLRenderer,
} from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { PointerLockControls } from "three/examples/jsm/controls/PointerLockControls.js";
import Stats from "three/examples/jsm/libs/stats.module.js";
import { DRACOLoader } from "three/examples/jsm/loaders/DRACOLoader.js";
import { GLTFLoader } from "three/examples/jsm/loaders/GLTFLoader.js";
import { KTX2Loader } from "three/examples/jsm/loaders/KTX2Loader.js";
import { CSS2DObject, CSS2DRenderer } from "three/examples/jsm/renderers/CSS2DRenderer.js";

import echo from "./echo?worker&url";

/** A PNG of one red pixel, made by hand for this check. */
const RED =
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg==";
const png = () => Uint8Array.from(atob(RED), (c) => c.charCodeAt(0));

function within<T>(work: Promise<T>): Promise<T> {
  return Promise.race([
    work,
    new Promise<T>((_, fail) => setTimeout(() => fail(new Error("no answer in 3 s")), 3000)),
  ]);
}

/** Draws `texture` on a square over the whole view; the colour in its middle. */
function shown(renderer: WebGLRenderer, texture: Texture): string {
  const scene = new Scene();
  const mesh = new Mesh(new BoxGeometry(8, 8, 0.1), new MeshBasicMaterial({ map: texture }));
  mesh.position.z = -2;
  scene.add(mesh);
  renderer.render(scene, new PerspectiveCamera(70, 1, 0.1, 10));
  const gl = renderer.getContext();
  const pixel = new Uint8Array(4);
  gl.readPixels(32, 32, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixel);
  return pixel[0] !== undefined && pixel[0] > 200 && (pixel[1] ?? 255) < 60
    ? "red"
    : `not red: ${pixel}`;
}

export async function probes(): Promise<Record<string, string>> {
  const out: Record<string, string> = {};
  const probe = async (name: string, work: () => unknown) => {
    const before = violations().length;
    let said: string;
    try {
      said = String((await within(Promise.resolve(work()))) ?? "ok");
    } catch (error) {
      said = `FAILS: ${error instanceof Error ? error.message : String(error)}`;
    }
    await new Promise((next) => setTimeout(next, 20));
    const blocked = violations().slice(before);
    out[name] = blocked.length > 0 ? `${said} | blocked: ${blocked.join(", ")}` : said;
  };

  const canvas = document.createElement("canvas");
  canvas.width = 64;
  canvas.height = 64;
  const renderer = new WebGLRenderer({ canvas });

  await probe("Object.prototype is frozen", () => Object.isFrozen(Object.prototype));
  await probe("WebGLRenderer, seven materials with lights and shadows", () => {
    renderer.shadowMap.enabled = true;
    const scene = new Scene();
    scene.background = new Color(0x102030);
    const sun = new DirectionalLight(0xffffff, 3);
    sun.castShadow = true;
    scene.add(sun, new AmbientLight(0xffffff, 1));
    const box = new BoxGeometry(1, 1, 1);
    for (const material of [
      new MeshBasicMaterial(),
      new MeshLambertMaterial(),
      new MeshStandardMaterial(),
      new MeshPhysicalMaterial({ clearcoat: 1 }),
    ]) {
      const mesh = new Mesh(box, material);
      mesh.castShadow = true;
      mesh.receiveShadow = true;
      scene.add(mesh);
    }
    const many = new InstancedMesh(box, new MeshLambertMaterial(), 4);
    many.setMatrixAt(0, new Matrix4());
    const line = new BufferGeometry();
    line.setAttribute("position", new Float32BufferAttribute([0, 0, 0, 1, 1, 1], 3));
    scene.add(
      many,
      new Line(line, new LineBasicMaterial()),
      new Points(line, new PointsMaterial()),
      new Sprite(new SpriteMaterial()),
      new Group(),
    );
    const camera = new PerspectiveCamera(70, 1, 0.1, 10);
    camera.position.z = 3;
    renderer.render(scene, camera);
    const failed = (renderer.info.programs ?? []).filter(
      (program) => (program as unknown as { diagnostics?: unknown }).diagnostics !== undefined,
    );
    const hits = new Raycaster();
    hits.setFromCamera(new Vector2(0, 0), camera);
    return `${renderer.info.programs?.length} programs, ${failed.length} with a complaint, GL error ${renderer.getContext().getError()}, a ray hits ${hits.intersectObjects(scene.children).length}`;
  });
  await probe("texture: raw pixels (DataTexture)", () => {
    const texture = new DataTexture(new Uint8Array([255, 0, 0, 255]), 1, 1);
    texture.needsUpdate = true;
    return shown(renderer, texture);
  });
  await probe("texture: a data: URL (TextureLoader, an <img>)", async () =>
    shown(renderer, await new TextureLoader().loadAsync(`data:image/png;base64,${RED}`)),
  );
  await probe("texture: a file of the app's own (TextureLoader)", async () =>
    shown(renderer, await new TextureLoader().loadAsync("/red.png")),
  );
  await probe("texture: PNG bytes through createImageBitmap(Blob), no URL", async () => {
    const bitmap = await createImageBitmap(new Blob([png()], { type: "image/png" }));
    return shown(renderer, new CanvasTexture(bitmap));
  });
  await probe("texture: a blob: URL (TextureLoader)", async () => {
    const url = URL.createObjectURL(new Blob([png()], { type: "image/png" }));
    return shown(renderer, await new TextureLoader().loadAsync(url));
  });
  await probe("ImageBitmapLoader, a file of the app's own (it uses fetch)", async () => {
    await new ImageBitmapLoader().loadAsync("/red.png");
  });
  await probe("OrbitControls", () => {
    new OrbitControls(new PerspectiveCamera(), canvas).update();
  });
  await probe("PointerLockControls", () => {
    new PointerLockControls(new PerspectiveCamera(), canvas).dispose();
  });
  await probe("CSS2DRenderer (labels as elements)", () => {
    const labels = new CSS2DRenderer();
    labels.setSize(64, 64);
    document.body.append(labels.domElement);
    const scene = new Scene();
    const name = document.createElement("div");
    name.textContent = "a name";
    const label = new CSS2DObject(name);
    label.position.z = -2;
    scene.add(label);
    const camera = new PerspectiveCamera(70, 1, 0.1, 10);
    labels.render(scene, camera);
    const { position, transform } = name.style;
    labels.domElement.remove();
    return `${position}, ${transform === "" ? "no transform" : "placed"}`;
  });
  await probe("Stats (its panel writes its style through cssText)", () => {
    const stats = new Stats();
    document.body.append(stats.dom);
    const { position } = getComputedStyle(stats.dom);
    stats.dom.remove();
    return position;
  });
  await probe("GLTFLoader, a model with a texture inside", async () => {
    const bytes = png();
    const json = {
      asset: { version: "2.0" },
      scene: 0,
      scenes: [{ nodes: [0] }],
      nodes: [{ mesh: 0 }],
      meshes: [{ primitives: [{ attributes: { POSITION: 0 }, material: 0 }] }],
      materials: [{ pbrMetallicRoughness: { baseColorTexture: { index: 0 } } }],
      textures: [{ source: 0 }],
      images: [{ bufferView: 1, mimeType: "image/png" }],
      accessors: [
        {
          bufferView: 0,
          componentType: 5126,
          count: 3,
          type: "VEC3",
          min: [0, 0, 0],
          max: [0, 0, 0],
        },
      ],
      bufferViews: [
        { buffer: 0, byteOffset: 0, byteLength: 36 },
        { buffer: 0, byteOffset: 36, byteLength: bytes.length },
      ],
      buffers: [{ byteLength: 36 + bytes.length }],
    };
    const text = new TextEncoder().encode(JSON.stringify(json));
    const pad = (length: number) => (length + 3) & ~3;
    const binary = 36 + bytes.length;
    const total = 12 + 8 + pad(text.length) + 8 + pad(binary);
    const glb = new Uint8Array(total);
    const view = new DataView(glb.buffer);
    view.setUint32(0, 0x46546c67, true);
    view.setUint32(4, 2, true);
    view.setUint32(8, total, true);
    view.setUint32(12, pad(text.length), true);
    view.setUint32(16, 0x4e4f534a, true);
    glb.fill(0x20, 20, 20 + pad(text.length));
    glb.set(text, 20);
    const at = 20 + pad(text.length);
    view.setUint32(at, pad(binary), true);
    view.setUint32(at + 4, 0x004e4942, true);
    glb.set(bytes, at + 8 + 36);
    const model = await new GLTFLoader().parseAsync(glb.buffer, "");
    const mesh = model.scene.children[0] as Mesh<BufferGeometry, MeshStandardMaterial>;
    return mesh.material.map === null
      ? "FAILS: the model came without its texture"
      : "with its texture";
  });
  await probe("DRACOLoader (a worker from a string, WebAssembly)", async () => {
    const draco = new DRACOLoader();
    draco.setDecoderPath("/draco/");
    await (
      draco as unknown as { preload: () => unknown; decoderPending: Promise<unknown> }
    ).preload();
    await (draco as unknown as { decoderPending: Promise<unknown> }).decoderPending;
    const url = URL.createObjectURL(new Blob(["postMessage(1)"], { type: "text/javascript" }));
    return worker(url);
  });
  await probe("KTX2Loader (a worker from a string, WebAssembly)", async () => {
    await (
      new KTX2Loader().detectSupport(renderer) as unknown as { init: () => Promise<unknown> }
    ).init();
  });
  await probe("a worker from a blob: URL", () =>
    worker(URL.createObjectURL(new Blob(["postMessage(1)"], { type: "text/javascript" }))),
  );
  await probe("a worker from a file of the app's own", () => worker(echo));
  await probe("WebAssembly", async () => {
    await WebAssembly.instantiate(new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0]));
  });
  await probe("a <style> element", () => {
    const style = document.createElement("style");
    style.textContent = "canvas { opacity: 0.5 }";
    document.head.append(style);
    const { opacity } = getComputedStyle(canvas);
    style.remove();
    return opacity;
  });
  renderer.dispose();
  return out;
}

function worker(url: string): Promise<string> {
  return new Promise((done, fail) => {
    const made = new Worker(url, { type: "module" });
    made.onmessage = () => {
      done("answers");
      made.terminate();
    };
    made.onerror = () => fail(new Error("the worker did not start"));
    made.postMessage(0);
  });
}

/** What the policy blocked so far, as the runner's init script notes it. */
function violations(): string[] {
  return (globalThis as unknown as { blocked: string[] }).blocked;
}
