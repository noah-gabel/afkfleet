// For the rig's case "adapter": a program on Windows between our translator, which is in a container, and the
// listener. A container can't reach the address of Docker's and WSL's own adapter, and the game, which runs on
// Windows, can (both seen 2026-12-29). So the translator's UDP goes to this program, and from here to that address.
import { createSocket } from "node:dgram";
import { createConnection, createServer } from "node:net";

/**
 * The answers of the listener's, with one way left to it: the candidate with this address leads to the relay
 * instead, and every other candidate is gone.
 * @returns the whole answers in the bytes so far, and the rest
 */
export function rewritten(bytes, address, via) {
  const whole = [];
  let rest = bytes;
  for (;;) {
    const end = rest.indexOf("\r\n\r\n");
    if (end < 0) break;
    const head = rest.subarray(0, end + 4).toString("latin1");
    const length = Number(head.match(/^content-length: *(\d+)\r$/im)?.[1] ?? 0);
    if (rest.length < end + 4 + length) break;
    const body = rest.subarray(end + 4, end + 4 + length).toString("latin1");
    const lines = body.split("\n").flatMap((line) => {
      const words = line.split(" ");
      if (!line.startsWith("a=candidate:")) return [line];
      return words[4] === address
        ? [[...words.slice(0, 4), via.address, String(via.port), ...words.slice(6)].join(" ")]
        : [];
    });
    const answer = Buffer.from(lines.join("\n"), "latin1");
    whole.push(
      Buffer.from(head.replace(/^(content-length: *)\d+(\r)$/im, `$1${answer.length}$2`), "latin1"),
      answer,
    );
    rest = rest.subarray(end + 4 + length);
  }
  return { answers: Buffer.concat(whole), rest };
}

/** Opens a port on 127.0.0.1, TCP and UDP, for the translator, and counts what goes over UDP each way. */
export async function relay({ port, to, listener, address }) {
  const count = { there: 0, back: 0 };
  const ways = new Map();
  const udp = createSocket("udp4");
  udp.on("error", () => {});
  udp.on("message", (data, from) => {
    const key = `${from.address}:${from.port}`;
    if (!ways.has(key)) {
      const socket = createSocket("udp4");
      socket.on("error", () => {});
      socket.on("message", (answer) => {
        count.back++;
        udp.send(answer, from.port, from.address);
      });
      ways.set(key, { socket, ready: new Promise((done) => socket.connect(listener, to, done)) });
    }
    const { socket, ready } = ways.get(key);
    count.there++;
    ready.then(() => socket.send(data, () => {}));
  });
  const tcp = createServer((client) => {
    const server = createConnection({ host: "127.0.0.1", port: listener });
    let rest = Buffer.alloc(0);
    client.pipe(server);
    server.on("data", (data) => {
      const done = rewritten(Buffer.concat([rest, data]), to, { address, port });
      rest = done.rest;
      client.write(done.answers);
    });
    server.on("end", () => client.end());
    for (const socket of [client, server]) {
      socket.on("error", () => {});
      socket.on("close", () => {
        client.destroy();
        server.destroy();
      });
    }
  });
  await new Promise((done) => udp.bind(port, "127.0.0.1", done));
  await new Promise((done) => tcp.listen(port, "127.0.0.1", done));
  return {
    count,
    close() {
      tcp.close();
      udp.close();
      for (const { socket } of ways.values()) socket.close();
    },
  };
}
