// What a recording's snapshot costs as one message a chunk, which bounds every message whatever
// a server builds: node scripts/chunks.mjs <recording>…
import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { deflateRawSync } from "node:zlib";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../..");
for (const name of process.argv.slice(2)) {
  const file = readFileSync(path.join(root, "target/s3/rec", `${name}.rec`));
  const message = file.subarray(8, 8 + file.readUInt32LE(4));
  let at = 1;
  const varint = () => {
    let value = 0;
    for (let shift = 0; ; shift += 7) {
      const byte = message[at];
      at += 1;
      value += (byte & 0x7f) * 2 ** shift;
      if (byte < 0x80) return value;
    }
  };
  const start = at;
  for (let left = varint(); left > 0; left -= 1) {
    const length = varint();
    at += length;
  }
  const names = message.subarray(start, at);
  const radius = message[at];
  at += 12;
  const chunks = [];
  for (let chunk = 0; chunk < (2 * radius + 1) ** 2; chunk += 1) {
    const from = at;
    for (let left = message[at++]; left > 0; left -= 1) {
      at += 1;
      const palette = varint();
      for (let n = 0; n < palette; n += 1) varint();
      if (palette > 1) at += palette <= 256 ? 4096 : 8192;
    }
    chunks.push(message.subarray(from, at));
  }
  if (at !== message.length) throw new Error(`${name}: ${message.length - at} bytes left`);
  for (const level of [1, 6]) {
    const sizes = chunks.map((chunk) => deflateRawSync(chunk, { level }).length);
    const sum = sizes.reduce((a, b) => a + b, 0);
    console.log(
      `${name}, level ${level}: names ${deflateRawSync(names, { level }).length}, ${chunks.length} chunks ${sum}, ` +
        `middle ${sizes.sort((a, b) => a - b)[sizes.length >> 1]}, largest ${sizes.at(-1)}; in one ${deflateRawSync(message, { level }).length}`,
    );
  }
}
