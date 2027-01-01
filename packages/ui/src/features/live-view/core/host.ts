// Where a core runs: in a worker, or where there's none in the page, between its own tasks.
import type { FromCore, ToCore } from "./protocol";
import { inSlices } from "./slices";

export interface Host {
  send(message: ToCore): void;
  /** Ends it. Nothing is answered after. */
  close(): void;
}

/** How long a slice may keep the page waiting, in ms: half of a frame at 60 a second. */
const PAGE_SLICE = 8;

/** What a message hands over instead of copying it. */
function handedOver(message: ToCore): Transferable[] {
  return "bytes" in message && message.bytes !== null ? [message.bytes.buffer] : [];
}

function inWorker(answer: (message: FromCore) => void, broke: () => void): Host {
  const worker = new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
  worker.onmessage = ({ data }: MessageEvent<FromCore>) => answer(data);
  // A file that doesn't load, a fault in it, or too little memory: there's no more to come.
  worker.onerror = broke;
  worker.onmessageerror = broke;
  return {
    send: (message) => worker.postMessage(message, handedOver(message)),
    close: () => worker.terminate(),
  };
}

/** A core in the page itself. */
export function inPage(answer: (message: FromCore) => void): Host {
  const timers = new Set<ReturnType<typeof setTimeout>>();
  let open = true;
  const take = inSlices(
    { now: () => performance.now(), send: (message) => open && answer(message) },
    PAGE_SLICE,
    (run) => {
      const timer = setTimeout(() => {
        timers.delete(timer);
        run();
      }, 0);
      timers.add(timer);
    },
  );
  return {
    send: (message) => {
      if (open) {
        take(message);
      }
    },
    close: () => {
      open = false;
      for (const timer of timers) {
        clearTimeout(timer);
      }
      timers.clear();
    },
  };
}

/** Opens a core; `broke` is called if it can't go on. */
export function openHost(answer: (message: FromCore) => void, broke: () => void): Host {
  return typeof Worker === "undefined" ? inPage(answer) : inWorker(answer, broke);
}
