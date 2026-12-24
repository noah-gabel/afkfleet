// What the runner (run.mjs) calls: `s3.probes()`, `s3.scene(…)`, `s3.play(…)`.
import { bytes } from "./ipc";
import { readJar } from "./jar";
import type { Pack } from "./mesh";
import { probes } from "./probes";
import { View } from "./view";
import { frames, World } from "./world";

const canvas = document.querySelector<HTMLCanvasElement>("#view");
if (canvas === null) {
  throw new Error("no canvas");
}

interface Shown {
  view: View;
  world: World;
  record: ReturnType<typeof frames>;
}
let shown: Shown | undefined;

const middle = (list: number[], part: number) =>
  [...list].sort((a, b) => a - b)[Math.min(list.length - 1, Math.floor(list.length * part))] ?? 0;
const round = (value: number) => Math.round(value * 100) / 100;

/** The JavaScript heap in MiB, after a collection where the runner turned `gc` on. */
function heap(): number {
  (globalThis as { gc?: () => void }).gc?.();
  const memory = (performance as unknown as { memory?: { usedJSHeapSize: number } }).memory;
  return round((memory?.usedJSHeapSize ?? 0) / 2 ** 20);
}

/** Loads a recording's snapshot and the pack, meshes every section and draws once. */
async function scene(record: string, greedy: boolean) {
  const before = heap();
  const start = performance.now();
  const [pack, pixels, recorded] = await Promise.all([
    bytes("pack").then((raw) => JSON.parse(new TextDecoder().decode(raw)) as Pack),
    bytes("layers"),
    bytes(record),
  ]);
  const loaded = performance.now();
  const list = frames(recorded);
  const world = new World();
  const first = list[0];
  if (first === undefined) {
    throw new Error("an empty recording");
  }
  const touched = world.take(first.message);
  const decoded = performance.now();
  const view = new View(canvas as HTMLCanvasElement, world, pack, pixels, greedy);
  view.resize(1200, 800, 1);
  const made = performance.now();
  const { mesh, upload } = view.update(touched);
  const meshed = performance.now();
  shown = { view, world, record: list };
  // Above the highest block of the middle column, looking down over the area.
  let top = world.minY;
  const centre = world.radius * world.side + world.radius;
  for (let section = world.height - 1; section >= 0 && top === world.minY; section -= 1) {
    const blocks = world.sections.get(centre * world.height + section);
    for (let y = 15; y >= 0 && blocks !== undefined; y -= 1) {
      if ((blocks[(y << 8) | 0x88] ?? 0) !== world.air()) {
        top = world.minY + section * 16 + y + 1;
        break;
      }
    }
  }
  view.origin.set(8, top, 8);
  turn(0);
  view.draw();
  const drawn = performance.now();
  const gl = view.renderer.getContext();
  const info = gl.getExtension("WEBGL_debug_renderer_info");
  return {
    ms: {
      load: round(loaded - start),
      decode: round(decoded - loaded),
      renderer: round(made - decoded),
      mesh: round(mesh),
      "geometry objects": round(upload),
      "first frame (shaders, textures, uploads)": round(drawn - meshed),
    },
    sections: touched.size,
    "ms a section": round(mesh / touched.size),
    triangles: view.triangles,
    "vertex bytes": view.bytes,
    "drawn now": {
      calls: view.renderer.info.render.calls,
      triangles: view.renderer.info.render.triangles,
    },
    "heap MiB": [before, heap()],
    gpu: info === null ? "" : String(gl.getParameter(info.UNMASKED_RENDERER_WEBGL)),
    layers: gl.getParameter((gl as WebGL2RenderingContext).MAX_ARRAY_TEXTURE_LAYERS) as number,
    error: gl.getError(),
  };
}

/** Moves the camera around the middle: `part` of a whole turn. */
function turn(part: number): void {
  if (shown === undefined) {
    return;
  }
  const { view } = shown;
  const angle = part * Math.PI * 2;
  view.camera.position.set(8 + Math.sin(angle) * 34, view.origin.y + 22, 8 + Math.cos(angle) * 34);
  view.camera.lookAt(view.origin);
}

/** The picture alone, for the runner's screenshot. */
function look(part: number): void {
  turn(part);
  shown?.view.entities(1);
  shown?.view.draw();
}

/** Plays the recording at its own speed while the camera turns, and measures every frame. */
async function play(seconds: number) {
  if (shown === undefined) {
    throw new Error("no scene");
  }
  const { view, world, record } = shown;
  const gl = view.renderer.getContext() as WebGL2RenderingContext;
  const timer = gl.getExtension("EXT_disjoint_timer_query_webgl2");
  const queries: WebGLQuery[] = [];
  const gpu: number[] = [];
  const apart: number[] = [];
  const cpu: number[] = [];
  const updates: number[] = [];
  let sections = 0;
  let next = 1;
  let movedAt = 0;
  let calls = 0;
  let triangles = 0;
  const start = performance.now();
  await new Promise<void>((done) => {
    let last = 0;
    const frame = (now: number) => {
      const at = performance.now() - start;
      if (last > 0) {
        apart.push(now - last);
      }
      last = now;
      const begun = performance.now();
      const dirty = new Set<number>();
      let arrived = false;
      while ((record[next]?.at ?? Number.POSITIVE_INFINITY) <= at) {
        const { message } = record[next] as (typeof record)[number];
        message.at = 0;
        if (message.bytes[0] === 3) {
          movedAt = at;
        }
        for (const key of world.take(message)) {
          for (const touched of around(world, key)) {
            dirty.add(touched);
          }
          arrived = true;
        }
        next += 1;
      }
      if (dirty.size > 0) {
        view.update(dirty);
        sections += dirty.size;
      }
      if (arrived) {
        updates.push(performance.now() - begun);
      }
      view.entities(Math.min(1, (at - movedAt) / 200));
      turn((at / 1000 / 20) % 1);
      const query = timer === null ? null : gl.createQuery();
      if (timer !== null && query !== null) {
        gl.beginQuery(timer.TIME_ELAPSED_EXT, query);
      }
      view.draw();
      if (timer !== null && query !== null) {
        gl.endQuery(timer.TIME_ELAPSED_EXT);
        queries.push(query);
      }
      while (
        queries[0] !== undefined &&
        gl.getQueryParameter(queries[0], gl.QUERY_RESULT_AVAILABLE)
      ) {
        gpu.push(gl.getQueryParameter(queries.shift() as WebGLQuery, gl.QUERY_RESULT) / 1e6);
      }
      cpu.push(performance.now() - begun);
      calls = Math.max(calls, view.renderer.info.render.calls);
      triangles = Math.max(triangles, view.renderer.info.render.triangles);
      if (at < seconds * 1000) {
        requestAnimationFrame(frame);
      } else {
        done();
      }
    };
    requestAnimationFrame(frame);
  });
  const of = (list: number[]) => ({
    middle: round(middle(list, 0.5)),
    p99: round(middle(list, 0.99)),
    most: round(Math.max(0, ...list)),
  });
  return {
    frames: apart.length,
    "frames a second": round((apart.length * 1000) / apart.reduce((sum, one) => sum + one, 0)),
    "ms between frames": of(apart),
    "ms of script a frame": of(cpu),
    "ms of GPU a frame": gpu.length > 0 ? of(gpu) : "no timer",
    updates: updates.length,
    "ms an update": of(updates),
    "sections meshed again": sections,
    "most calls": calls,
    "most triangles drawn": triangles,
    entities: world.entities.size,
    "heap MiB": heap(),
    memory: { ...view.renderer.info.memory },
    error: gl.getError(),
  };
}

/** Frames as fast as they go, each waited for on the GPU: what a slower PC has as its room. */
function flood(count: number): number {
  if (shown === undefined) {
    return 0;
  }
  const gl = shown.view.renderer.getContext();
  const pixel = new Uint8Array(4);
  const start = performance.now();
  for (let n = 0; n < count; n += 1) {
    turn(n / count);
    shown.view.draw();
    gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixel);
  }
  return round((performance.now() - start) / count);
}

/** A section and the neighbours whose hidden faces a change at its edge can show. */
function* around(world: World, key: number): Generator<number> {
  yield key;
  const { height, side } = world;
  const section = key % height;
  const chunk = (key - section) / height;
  const cx = chunk % side;
  const cz = (chunk - cx) / side;
  if (section > 0) yield key - 1;
  if (section < height - 1) yield key + 1;
  if (cx > 0) yield world.key(cx - 1, cz, section);
  if (cx < side - 1) yield world.key(cx + 1, cz, section);
  if (cz > 0) yield world.key(cx, cz - 1, section);
  if (cz < side - 1) yield world.key(cx, cz + 1, section);
}

Object.assign(globalThis, { s3: { probes: () => probes(), readJar, scene, play, look, flood } });
