// A made-up recording in the feed's form, to build the page with before a server ran:
// rolling grass with ore, caves, trees, plants and a pond, then ten seconds of changes.
//   node scripts/synthetic.mjs
import { mkdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const SIDE = 5;
const MIN_Y = -64;
const names = [];
const index = (name) => {
  const at = names.indexOf(name);
  return at >= 0 ? at : names.push(name) - 1;
};
const hash = (x, y, z) => {
  let h = (x * 374761393 + y * 668265263 + z * 2147483647) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 2 ** 32;
};
const smooth = (t) => t * t * (3 - 2 * t);
const noise = (x, y, z) => {
  const [i, j, k] = [Math.floor(x), Math.floor(y), Math.floor(z)];
  const [u, v, w] = [smooth(x - i), smooth(y - j), smooth(z - k)];
  let sum = 0;
  for (let c = 0; c < 8; c += 1) {
    const [a, b, d] = [c & 1, (c >> 1) & 1, c >> 2];
    sum += hash(i + a, j + b, k + d) * (a ? u : 1 - u) * (b ? v : 1 - v) * (d ? w : 1 - w);
  }
  return sum;
};
const ground = (x, z) =>
  Math.floor(64 + 14 * noise(x / 24, 0, z / 24) + 4 * noise(x / 7, 9, z / 7) - 8);
const block = (x, y, z) => {
  const top = ground(x, z);
  if (y > top) {
    if (y <= 62) return "water[level=0]";
    const [tx, tz] = [Math.round(x / 9) * 9, Math.round(z / 9) * 9];
    const at = ground(tx, tz);
    if (at > 62 && hash(tx, 1, tz) < 0.5) {
      if (x === tx && z === tz && y <= at + 5) return "oak_log[axis=y]";
      if (Math.abs(x - tx) <= 2 && Math.abs(z - tz) <= 2 && y >= at + 4 && y <= at + 6)
        return "oak_leaves[distance=1,persistent=false,waterlogged=false]";
    }
    if (y === top + 1 && top > 62) {
      const h = hash(x, 5, z);
      if (h < 0.2) return "short_grass";
      if (h < 0.23) return "poppy";
    }
    return "air";
  }
  if (y > -60 && noise(x / 9, y / 7, z / 9) > 0.72) return y < -54 ? "lava[level=0]" : "air";
  if (y === MIN_Y || (y < MIN_Y + 4 && hash(x, y, z) < 0.5)) return "bedrock";
  if (y === top) return top > 62 ? "grass_block[snowy=false]" : "sand";
  if (y > top - 4) return "dirt";
  const h = hash(x, y, z);
  if (noise(x / 3, y / 3, z / 3) > 0.8)
    return ["coal_ore", "iron_ore", "copper_ore"][Math.floor(h * 3)];
  if (noise(x / 11 + 50, y / 9, z / 11) > 0.7)
    return ["granite", "andesite", "diorite"][Math.floor(noise(x / 40, 3, z / 40) * 3)];
  return y < 0 ? "deepslate[axis=y]" : "stone";
};
const out = [];
const var_ = (list, value) => {
  let v = value;
  while (v >= 128) {
    list.push((v & 127) | 128);
    v = Math.floor(v / 128);
  }
  list.push(v);
};
const message = (kind, body, from) => {
  const head = [kind];
  var_(head, names.length - from);
  for (const name of names.slice(from)) {
    var_(head, name.length);
    head.push(...Buffer.from(name));
  }
  return Buffer.concat([Buffer.from(head), Buffer.from(body)]);
};
const frame = (at, bytes) => {
  const head = Buffer.alloc(8);
  head.writeUInt32LE(at, 0);
  head.writeUInt32LE(bytes.length, 4);
  out.push(head, bytes);
};
const parts = [Buffer.from([2, 0, 0, 0, 0, 0, 0, 0, 0, 0xc0, 0xff, 24])];
index("air");
for (let cz = 0; cz < SIDE; cz += 1) {
  for (let cx = 0; cx < SIDE; cx += 1) {
    const kept = [];
    for (let section = 0; section < 24; section += 1) {
      const palette = [];
      const blocks = Buffer.alloc(4096);
      let some = false;
      for (let n = 0; n < 4096; n += 1) {
        const name = block(
          cx * 16 + (n & 15),
          MIN_Y + section * 16 + (n >> 8),
          cz * 16 + ((n >> 4) & 15),
        );
        some ||= name !== "air";
        const state = index(name);
        let at = palette.indexOf(state);
        if (at < 0) at = palette.push(state) - 1;
        blocks[n] = at;
      }
      if (some) {
        const head = [section];
        var_(head, palette.length);
        for (const state of palette) var_(head, state);
        kept.push(Buffer.from(head), palette.length > 1 ? blocks : Buffer.alloc(0));
      }
    }
    parts.push(Buffer.from([kept.length / 2]), ...kept);
  }
}
frame(0, message(1, Buffer.concat(parts), 0));
for (let tick = 1; tick <= 40; tick += 1) {
  const from = names.length;
  const body = [];
  var_(body, 0);
  var_(body, 4);
  for (let n = 0; n < 4; n += 1) {
    var_(body, 6 + n * 3);
    body.push(8);
    var_(body, 20);
    for (let c = 0; c < 20; c += 1) {
      const place = Math.floor(hash(tick, n, c) * 4096);
      body.push(place & 255, place >> 8);
      var_(body, index(tick % 2 === 0 ? "air" : "wheat[age=7]"));
    }
  }
  frame(tick * 250, message(2, body, from));
}
const folder = fileURLToPath(new URL("../../../target/s3/rec/", import.meta.url));
mkdirSync(folder, { recursive: true });
writeFileSync(`${folder}synthetic.rec`, Buffer.concat(out));
console.log(`${names.length} states, ${Buffer.concat(out).length} bytes`);
