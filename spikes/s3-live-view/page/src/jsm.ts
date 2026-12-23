// Imports every addon of three.js (examples/jsm) and its three builds one by one, with
// `Object.prototype` frozen: which don't even load.
const addons = import.meta.glob("../node_modules/three/examples/jsm/**/*.js") as Record<
  string,
  () => Promise<unknown>
>;
const builds: Record<string, () => Promise<unknown>> = {
  three: () => import("three"),
  "three/webgpu": () => import("three/webgpu"),
  "three/tsl": () => import("three/tsl"),
};
const failed: string[] = [];
let count = 0;
for (const [name, load] of Object.entries({ ...builds, ...addons })) {
  count += 1;
  try {
    await load();
  } catch (error) {
    failed.push(`${name.replace("../node_modules/three/examples/", "")}: ${error}`);
  }
}
Object.assign(globalThis, { jsm: { count, failed } });
