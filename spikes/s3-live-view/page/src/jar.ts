// The jar read by the page instead of by Rust: the whole file over IPC, its entries through the
// browser's own DecompressionStream and PNG decoder. No blob: URL, no library.
import { bytes } from "./ipc";

const WANTED =
  /^assets\/minecraft\/(blockstates\/.+\.json|models\/block\/.+\.json|textures\/block\/.+\.png)$/;

async function inflate(packed: Uint8Array): Promise<ArrayBuffer> {
  const stream = new Blob([packed as Uint8Array<ArrayBuffer>])
    .stream()
    .pipeThrough(new DecompressionStream("deflate-raw"));
  return new Response(stream).arrayBuffer();
}

export async function readJar(): Promise<Record<string, number>> {
  const start = performance.now();
  const file = await bytes("jar");
  const fetched = performance.now();
  const view = new DataView(file);
  const text = new TextDecoder();
  let end = file.byteLength - 22;
  while (end > 0 && view.getUint32(end, true) !== 0x06054b50) {
    end -= 1;
  }
  const entries: { name: string; method: number; packed: number; header: number }[] = [];
  let at = view.getUint32(end + 16, true);
  for (let n = view.getUint16(end + 10, true); n > 0; n -= 1) {
    const length = view.getUint16(at + 28, true);
    const name = text.decode(new Uint8Array(file, at + 46, length));
    if (WANTED.test(name)) {
      entries.push({
        name,
        method: view.getUint16(at + 10, true),
        packed: view.getUint32(at + 20, true),
        header: view.getUint32(at + 42, true),
      });
    }
    at += 46 + length + view.getUint16(at + 30, true) + view.getUint16(at + 32, true);
  }
  const listed = performance.now();
  let json = 0;
  let pictures = 0;
  const canvas = new OffscreenCanvas(16, 16);
  const pen = canvas.getContext("2d", { willReadFrequently: true });
  const layers: Uint8ClampedArray[] = [];
  let jsonMs = 0;
  for (const entry of entries) {
    const begun = performance.now();
    const from =
      entry.header +
      30 +
      view.getUint16(entry.header + 26, true) +
      view.getUint16(entry.header + 28, true);
    const packed = new Uint8Array(file, from, entry.packed);
    const content = entry.method === 8 ? await inflate(packed) : packed.slice().buffer;
    if (entry.name.endsWith(".json")) {
      JSON.parse(text.decode(content));
      json += 1;
      jsonMs += performance.now() - begun;
    } else {
      const picture = await createImageBitmap(new Blob([content], { type: "image/png" }));
      pen?.clearRect(0, 0, 16, 16);
      pen?.drawImage(picture, 0, 0, picture.width, picture.width, 0, 0, 16, 16);
      const pixels = pen?.getImageData(0, 0, 16, 16).data;
      if (pixels !== undefined) {
        layers.push(pixels);
      }
      picture.close();
      pictures += 1;
    }
  }
  const done = performance.now();
  const memory = (performance as unknown as { memory?: { usedJSHeapSize: number } }).memory;
  return {
    "MiB over IPC": Math.round(file.byteLength / 2 ** 20),
    "ms over IPC (the stand-in's)": Math.round(fetched - start),
    "ms for the directory": Math.round(listed - fetched),
    "JSON files": json,
    "ms for them": Math.round(jsonMs),
    pictures,
    "ms for them too": Math.round(done - listed - jsonMs),
    "heap MiB": Math.round((memory?.usedJSHeapSize ?? 0) / 2 ** 20),
  };
}
